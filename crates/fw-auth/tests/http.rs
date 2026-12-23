//! Parcours complet, sur chaque base disponible.

#![allow(clippy::unwrap_used)]

use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, header};
use fw_auth::{Accounts, Settings};
use fw_data::Kind;
use fw_data::migration::Migrator;
use fw_data::sea_orm::{ConnectionTrait, Database, DatabaseConnection, Statement};
use fw_runtime::access::{Guard, Routes};
use fw_runtime::protection::Client;
use serde_json::{Value, json};
use tower::ServiceExt;

const PASSWORD: &str = "une phrase assez longue";

struct App {
    router: Router,
    /// Dernier nombre de l'adresse du client.
    client: u8,
    cookie: String,
}

impl App {
    fn new(database: DatabaseConnection, settings: Settings) -> Self {
        let accounts = Arc::new(Accounts::new(database, settings));
        let verifier = Arc::clone(&accounts);
        let guard = Guard::new(move |token| {
            let accounts = Arc::clone(&verifier);
            async move { accounts.authenticate(&token).await }
        });
        let routes = Routes::new().nest("/auth", fw_auth::routes(accounts));
        Self {
            router: routes.into_router(guard),
            client: 1,
            cookie: String::new(),
        }
    }

    async fn call(&mut self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let client = Client(IpAddr::from([10, 0, 0, self.client]));
        let request = Request::builder()
            .method(method)
            .uri(format!("/auth{path}"))
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &self.cookie)
            .extension(client)
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        if let Some(cookie) = response.headers().get(header::SET_COOKIE) {
            let cookie = cookie.to_str().unwrap();
            assert!(
                cookie.contains("HttpOnly") && cookie.contains("Secure"),
                "{cookie}"
            );
            self.cookie = cookie.split(';').next().unwrap().to_owned();
        }
        let status = response.status().as_u16();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn login(&mut self, email: &str, password: &str) -> u16 {
        let body = json!({ "email": email, "password": password });
        self.call("POST", "/connexion", body).await.0
    }
}

async fn scenario(kind: Kind, url: &str) {
    let database = Database::connect(url).await.unwrap();
    let migrator = Migrator::new("auth", kind, fw_auth::migrations);
    migrator.apply(&database).await.unwrap();
    let mut app = App::new(database.clone(), Settings::default());
    let account = register(&mut app).await;
    replaces_sessions(&mut app, &database, &account).await;
    manages_roles(&mut app, &database, account["id"].as_i64().unwrap()).await;
    protects_with_a_code(&mut app).await;
    app.client = 4;
    changes_password(&mut app).await;
    migrator.revert(&database, 3).await.unwrap();
}

async fn register(app: &mut App) -> Value {
    let account = json!({ "email": " Ada@Exemple.fr ", "password": PASSWORD });
    let (status, created) = app.call("POST", "/inscription", account.clone()).await;
    assert_eq!((status, &created["roles"]), (201, &json!([])), "{created}");
    assert_eq!(app.call("POST", "/inscription", account).await.0, 409);
    assert_eq!(app.call("GET", "/moi", Value::Null).await.0, 401);
    created
}

/// Se reconnecter change le jeton et ferme l'ancien.
async fn replaces_sessions(app: &mut App, database: &DatabaseConnection, account: &Value) {
    assert_eq!(app.login("ada@exemple.fr", PASSWORD).await, 200);
    let first = app.cookie.clone();
    let expected = (200, account.clone());
    assert_eq!(app.call("GET", "/moi", Value::Null).await, expected);
    let query = Statement::from_string(
        database.get_database_backend(),
        "SELECT digest FROM auth_sessions",
    );
    let stored = database.query_one_raw(query).await.unwrap().unwrap();
    let token = first.split_once('=').unwrap().1;
    assert_ne!(stored.try_get::<String>("", "digest").unwrap(), token);

    assert_eq!(app.login("ada@exemple.fr", PASSWORD).await, 200);
    let second = std::mem::replace(&mut app.cookie, first);
    assert_ne!(app.cookie, second);
    assert_eq!(app.call("GET", "/moi", Value::Null).await.0, 401);
    app.cookie = second;
}

/// Un rôle s'applique à la session déjà ouverte.
async fn manages_roles(app: &mut App, database: &DatabaseConnection, id: i64) {
    assert_eq!(app.call("GET", "/comptes", Value::Null).await.0, 403);
    let insert = format!("INSERT INTO auth_roles (account_id, name) VALUES ({id}, 'admin')");
    database.execute_unprepared(&insert).await.unwrap();
    assert_eq!(app.call("GET", "/comptes", Value::Null).await.0, 200);
    let path = format!("/comptes/{id}/roles");
    for (path, roles, expected) in [
        (path.as_str(), json!([]), 409),
        (&path, json!(["Admin"]), 422),
        ("/comptes/999/roles", json!([]), 404),
    ] {
        let (status, _) = app.call("PUT", path, json!({ "roles": roles })).await;
        assert_eq!(status, expected, "{path} {roles}");
    }
    let roles = json!({ "roles": ["redacteur", "admin", "admin"] });
    let (status, changed) = app.call("PUT", &path, roles).await;
    assert_eq!(
        (status, &changed["roles"]),
        (200, &json!(["admin", "redacteur"]))
    );
}

/// Code de l'intervalle demandé, comme le ferait un téléphone.
fn code(secret: &str, offset: i64) -> String {
    let secret = totp_rs::Secret::try_from_base32(secret).unwrap();
    let totp = totp_rs::Builder::new()
        .with_secret(secret)
        .with_account_name("x");
    let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs();
    let time = now.checked_add_signed(offset * 30).unwrap();
    totp.build().unwrap().generate(time).to_string()
}

const SECOND_FACTOR: &str = "/double-authentification";

fn login_with(code: &str) -> Value {
    json!({ "email": "ada@exemple.fr", "password": PASSWORD, "code": code })
}

async fn protects_with_a_code(app: &mut App) {
    let (secret, recovery) = enrol(app).await;
    // Oublier le code n'est pas un essai raté : aucune limite n'est atteinte.
    let without_code = json!({ "email": "ada@exemple.fr", "password": PASSWORD });
    for _ in 0..6 {
        let (status, refused) = app.call("POST", "/connexion", without_code.clone()).await;
        assert_eq!(
            (status, &refused["fields"]["code"]),
            (401, &json!("est obligatoire"))
        );
    }
    app.client = 3;
    for code in [code(&secret, 0), recovery] {
        assert_eq!(
            app.call("POST", "/connexion", login_with(&code)).await.0,
            200
        );
        // Un code ne sert qu'une fois.
        assert_eq!(
            app.call("POST", "/connexion", login_with(&code)).await.0,
            401
        );
    }
    let removal = json!({ "password": PASSWORD, "code": code(&secret, 1) });
    let path = format!("{SECOND_FACTOR}/retrait");
    assert_eq!(app.call("POST", &path, removal).await.0, 204);
    assert_eq!(app.login("ada@exemple.fr", PASSWORD).await, 200);
}

/// Active la protection. Rend le secret et un code de secours.
async fn enrol(app: &mut App) -> (String, String) {
    app.client = 2;
    let password = json!({ "password": PASSWORD });
    let wrong = json!({ "password": "faux" });
    assert_eq!(app.call("POST", SECOND_FACTOR, wrong).await.0, 401);
    let (status, enrolment) = app.call("POST", SECOND_FACTOR, password.clone()).await;
    assert_eq!(status, 200);
    assert!(
        enrolment["url"]
            .as_str()
            .unwrap()
            .starts_with("otpauth://totp/")
    );
    let secret = enrolment["secret"].as_str().unwrap().to_owned();

    // Sans premier code valide, la connexion ne change pas.
    assert_eq!(app.login("ada@exemple.fr", PASSWORD).await, 200);
    let activation = format!("{SECOND_FACTOR}/activation");
    let wrong = json!({ "code": "abcdef" });
    assert_eq!(app.call("POST", &activation, wrong).await.0, 401);
    // L'intervalle précédent est accepté, pour tolérer une horloge en retard.
    let first = json!({ "code": code(&secret, -1) });
    let (status, codes) = app.call("POST", &activation, first).await;
    assert_eq!(status, 200, "{codes}");
    assert_eq!(app.call("POST", SECOND_FACTOR, password).await.0, 401);
    // Un code recopié en majuscules reste valable.
    let recovery = codes["recovery_codes"][0].as_str().unwrap().to_uppercase();
    (secret, recovery)
}

/// Changer le mot de passe ferme toutes les sessions.
async fn changes_password(app: &mut App) {
    let new = "une autre phrase longue";
    let session = app.cookie.clone();
    for (current, expected) in [("faux", 401), (PASSWORD, 204)] {
        let body = json!({ "current": current, "new": new });
        assert_eq!(app.call("PUT", "/mot-de-passe", body).await.0, expected);
    }
    app.cookie = session;
    assert_eq!(app.call("GET", "/moi", Value::Null).await.0, 401);
    assert_eq!(app.login("ada@exemple.fr", PASSWORD).await, 401);
    assert_eq!(app.login("ada@exemple.fr", new).await, 200);
    let session = app.cookie.clone();
    assert_eq!(app.call("POST", "/deconnexion", Value::Null).await.0, 204);
    app.cookie = session;
    assert_eq!(app.call("GET", "/moi", Value::Null).await.0, 401);
}

async fn memory() -> DatabaseConnection {
    let mut options = fw_data::sea_orm::ConnectOptions::new("sqlite::memory:");
    options.max_connections(1);
    let database = Database::connect(options).await.unwrap();
    let migrator = Migrator::new("auth", Kind::Sqlite, fw_auth::migrations);
    migrator.apply(&database).await.unwrap();
    database
}

#[tokio::test]
async fn sqlite() {
    let directory = tempfile::tempdir().unwrap();
    let url = format!(
        "sqlite://{}/auth.sqlite?mode=rwc",
        directory.path().display()
    );
    scenario(Kind::Sqlite, &url).await;
}

async fn server(kind: Kind, variable: &str) {
    match std::env::var(variable) {
        Ok(url) => scenario(kind, &url).await,
        Err(_) => assert!(
            std::env::var_os("FW_TEST_ALL_DATABASES").is_none(),
            "{variable}"
        ),
    }
}

#[tokio::test]
async fn postgres() {
    server(Kind::Postgres, "FW_TEST_POSTGRES_URL").await;
}

#[tokio::test]
async fn mysql() {
    server(Kind::Mysql, "FW_TEST_MYSQL_URL").await;
}

#[tokio::test]
async fn freine_sans_reveler_les_comptes() {
    let mut app = App::new(memory().await, Settings::default());
    let account = json!({ "email": "ada@exemple.fr", "password": PASSWORD });
    app.call("POST", "/inscription", account).await;
    let wrong = |email: &str| json!({ "email": email, "password": "faux" });
    let known = app
        .call("POST", "/connexion", wrong("ada@exemple.fr"))
        .await;
    let unknown = app
        .call("POST", "/connexion", wrong("bob@exemple.fr"))
        .await;
    assert_eq!(known.0, 401);
    assert_eq!(known, unknown);
    for _ in 0..4 {
        assert_eq!(app.login("ada@exemple.fr", "faux").await, 401);
    }
    // Même le bon mot de passe attend, sinon la limite serait contournable.
    assert_eq!(app.login("ada@exemple.fr", PASSWORD).await, 429);
    assert_eq!(app.login("bob@exemple.fr", "faux").await, 401);
}

#[tokio::test]
async fn expire_et_ferme_les_inscriptions() {
    let settings = Settings {
        session: Duration::ZERO,
        ..Settings::default()
    };
    let database = memory().await;
    let mut app = App::new(database.clone(), settings);
    for (email, password) in [("ada", PASSWORD), ("ada@x", PASSWORD), ("a@x.fr", "court")] {
        let body = json!({ "email": email, "password": password });
        assert_eq!(
            app.call("POST", "/inscription", body).await.0,
            422,
            "{email}"
        );
    }
    let account = json!({ "email": "ada@exemple.fr", "password": PASSWORD });
    assert_eq!(app.call("POST", "/inscription", account).await.0, 201);
    assert_eq!(app.login("ada@exemple.fr", PASSWORD).await, 200);
    assert_eq!(app.call("GET", "/moi", Value::Null).await.0, 401);

    let closed = Settings {
        open_registration: false,
        ..Settings::default()
    };
    let mut app = App::new(database, closed);
    let account = json!({ "email": "bob@exemple.fr", "password": PASSWORD });
    assert_eq!(app.call("POST", "/inscription", account).await.0, 403);
}
