//! Parcours complet, sur chaque base disponible.

#![allow(clippy::unwrap_used)]

#[path = "http/journal.rs"]
mod journal;

use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, header};
use imbolo_auth::{Accounts, Scope, Settings};
use imbolo_data::Kind;
use imbolo_data::migration::Migrator;
use imbolo_data::sea_orm::{ConnectionTrait, Database, DatabaseConnection, Statement};
use imbolo_mail::Mailer;
use imbolo_runtime::access::{Guard, Routes};
use imbolo_runtime::language::Languages;
use imbolo_runtime::protection::Client;
use serde_json::{Value, json};
use tower::ServiceExt;

const PASSWORD: &str = "une phrase assez longue";

struct App {
    accounts: Arc<Accounts>,
    router: Router,
    /// Dernier nombre de l'adresse du client.
    client: u8,
    cookie: String,
    /// Cookies de préférence reçus en dernier.
    preferences: Vec<String>,
    /// Langue du navigateur.
    language: &'static str,
    /// Total annoncé par la dernière liste.
    total: String,
}

const SEE: &str = "catalogue.produits.voir";
const ADD: &str = "catalogue.produits.ajouter";
/// Tous lisent les catégories : aucun droit `voir` ne s'accorde.
const CHANGE_CATEGORIES: &str = "catalogue.categories.modifier";

/// Réglages d'une application où chacun peut s'inscrire.
fn open() -> Settings {
    Settings {
        open_registration: true,
        permissions: &[
            Scope {
                title: "Produits",
                permissions: &[SEE, ADD],
            },
            Scope {
                title: "Catégories",
                permissions: &[CHANGE_CATEGORIES],
            },
        ],
        ..Settings::default()
    }
}

fn languages() -> Languages {
    Languages::new(&["fr", "en"]).unwrap()
}

impl App {
    fn new(database: DatabaseConnection, settings: Settings) -> Self {
        Self::serve(Accounts::new(database, settings))
    }

    fn serve(accounts: Accounts) -> Self {
        let accounts = Arc::new(accounts);
        let verifier = Arc::clone(&accounts);
        let guard = Guard::new(move |token| {
            let accounts = Arc::clone(&verifier);
            async move { accounts.authenticate(&token).await }
        });
        let journal = Arc::clone(&accounts);
        let guard = guard.with_journal(move |author, deed| {
            let accounts = Arc::clone(&journal);
            async move { accounts.note(author, deed).await }
        });
        let routes = imbolo_auth::routes(Arc::clone(&accounts));
        let routes = Routes::new().nest("/auth", routes);
        Self {
            accounts,
            router: routes.into_router(guard),
            client: 1,
            cookie: String::new(),
            preferences: Vec::new(),
            language: "fr",
            total: String::new(),
        }
    }

    async fn call(&mut self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let client = Client(IpAddr::from([10, 0, 0, self.client]));
        let request = Request::builder()
            .method(method)
            .uri(format!("/api/v1/auth{path}"))
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &self.cookie)
            .extension(client)
            .extension(languages().choose(None, Some(self.language)))
            .extension(languages())
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let cookies = response.headers().get_all(header::SET_COOKIE).iter();
        let cookies: Vec<_> = cookies.map(|cookie| cookie.to_str().unwrap()).collect();
        assert!(cookies.iter().all(|cookie| cookie.contains("Secure")));
        // Un client lit la langue et le fuseau, jamais la session.
        let (session, preferences): (Vec<_>, Vec<_>) = cookies
            .into_iter()
            .partition(|cookie| cookie.contains("HttpOnly"));
        if let Some(cookie) = session.first() {
            self.cookie = cookie.split(';').next().unwrap().to_owned();
        }
        if !preferences.is_empty() {
            self.preferences = preferences.into_iter().map(str::to_owned).collect();
        }
        let total = response.headers().get("x-total-count");
        self.total = total.map_or("", |total| total.to_str().unwrap()).to_owned();
        let status = response.status().as_u16();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    /// Vrai si la dernière réponse a effacé la langue et le fuseau.
    fn has_forgotten(&self) -> bool {
        let mut cookies = self.preferences.iter();
        self.preferences.len() == 2 && cookies.all(|cookie| cookie.contains("Max-Age=0"))
    }

    async fn login(&mut self, email: &str, password: &str) -> u16 {
        let body = json!({ "email": email, "password": password });
        self.call("POST", "/connexion", body).await.0
    }
}

async fn scenario(kind: Kind, url: &str) {
    let database = Database::connect(url).await.unwrap();
    let migrator = Migrator::new("auth", kind, imbolo_auth::migrations);
    migrator.apply(&database).await.unwrap();
    let mut app = App::new(database.clone(), open());
    let account = register(&mut app).await;
    // Les comptes déjà créés traversent l'ajout des préférences, des groupes et du journal.
    migrator.revert(&database, 3).await.unwrap();
    migrator.apply(&database).await.unwrap();
    remembers_preferences(&mut app).await;
    replaces_sessions(&mut app, &database, &account).await;
    manages_roles(&mut app, &database, account["id"].as_i64().unwrap()).await;
    grants_permissions(&mut app).await;
    app.client = 1;
    protects_with_a_code(&mut app).await;
    app.client = 4;
    changes_password(&mut app).await;
    checks_addresses(&database).await;
    journal::check(&mut app, &database).await;
    migrator.revert(&database, 7).await.unwrap();
}

async fn checks_addresses(database: &DatabaseConnection) {
    confirms_addresses(database).await;
    distinguishes_similar_addresses(database).await;
}

async fn register(app: &mut App) -> Value {
    let account = json!({ "email": " Ada@Exemple.fr ", "password": PASSWORD });
    let (status, created) = app.call("POST", "/inscription", account.clone()).await;
    assert_eq!((status, &created["roles"]), (201, &json!([])), "{created}");
    assert_eq!(app.call("POST", "/inscription", account).await.0, 409);
    assert_eq!(app.call("GET", "/moi", Value::Null).await.0, 401);
    created
}

/// La langue et le fuseau suivent la personne sur ses appareils, puis s'effacent.
async fn remembers_preferences(app: &mut App) {
    let path = "/preferences";
    assert_eq!(app.call("GET", path, Value::Null).await.0, 401);
    assert_eq!(app.login("ada@exemple.fr", PASSWORD).await, 200);
    assert!(app.has_forgotten());
    let none = json!({ "language": null, "zone": null });
    assert_eq!(
        app.call("GET", path, Value::Null).await,
        (200, none.clone())
    );
    refuses_unknown_preferences(app).await;
    keeps_preferences(app).await;
    let empty = json!({ "language": "", "zone": "" });
    assert_eq!(app.call("PUT", path, empty).await, (200, none));
    assert!(app.has_forgotten());
    app.call("POST", "/deconnexion", Value::Null).await;
}

async fn keeps_preferences(app: &mut App) {
    let path = "/preferences";
    let chosen = json!({ "language": "en", "zone": "Asia/Tokyo" });
    let saved = app.call("PUT", path, chosen.clone()).await;
    assert_eq!(saved, (200, chosen.clone()));
    app.call("POST", "/deconnexion", Value::Null).await;
    assert!(app.has_forgotten());
    assert_eq!(app.login("ada@exemple.fr", PASSWORD).await, 200);
    assert!(app.preferences[0].starts_with("langue=en; Path=/; SameSite=Lax; Max-Age=604800"));
    assert!(app.preferences[1].starts_with("fuseau=Asia/Tokyo; "));
    assert_eq!(app.call("GET", path, Value::Null).await, (200, chosen));
}

async fn refuses_unknown_preferences(app: &mut App) {
    for (field, value) in [
        ("language", "de"),
        ("zone", "Mars/Olympe"),
        ("zone", "a; b"),
    ] {
        let body = json!({ field: value });
        let (status, error) = app.call("PUT", "/preferences", body).await;
        assert_eq!(status, 422, "{field}");
        assert!(error["fields"][field].is_string(), "{error}");
    }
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

/// Les droits d'un groupe suivent la session déjà ouverte de ses membres.
async fn grants_permissions(app: &mut App) {
    app.client = 9;
    let account = json!({ "email": "membre@exemple.fr", "password": PASSWORD });
    let (_, member) = app.call("POST", "/comptes", account).await;
    let account = format!("/comptes/{}", member["id"]);
    // Une autre personne, donc un autre navigateur.
    let administrator = std::mem::take(&mut app.cookie);
    assert_eq!(app.login("membre@exemple.fr", PASSWORD).await, 200);
    let session = std::mem::replace(&mut app.cookie, administrator.clone());
    refuses_wrong_groups(app).await;
    joins_a_group(app, &account).await;

    app.cookie.clone_from(&session);
    refuses_a_member(app, &account).await;
    assert_eq!(permissions(app, &session).await, json!([ADD, SEE]));

    app.cookie.clone_from(&administrator);
    reduces_a_group(app).await;
    assert_eq!(permissions(app, &session).await, json!([SEE]));

    app.cookie.clone_from(&administrator);
    leaves_a_deleted_group(app, &account).await;
    assert_eq!(permissions(app, &session).await, json!([ADD]));
    app.cookie = administrator;
}

async fn reduces_a_group(app: &mut App) {
    let rights = json!({ "permissions": [SEE] });
    let reduced = app.call("PUT", "/groupes/vendeurs/droits", rights);
    assert_eq!(reduced.await.1["members"], json!(1));
}

fn sellers() -> Value {
    json!({ "name": "vendeurs", "permissions": [ADD, SEE, SEE] })
}

async fn joins_a_group(app: &mut App, account: &str) {
    let (status, created) = app.call("POST", "/groupes", sellers()).await;
    let expected = json!({ "name": "vendeurs", "members": 0, "permissions": [ADD, SEE] });
    assert_eq!((status, created), (201, expected));
    assert_eq!(app.call("POST", "/groupes", sellers()).await.0, 409);
    let roles = json!({ "roles": ["vendeurs"] });
    let (_, joined) = app.call("PUT", &format!("{account}/roles"), roles).await;
    assert_eq!(joined["permissions"], json!([ADD, SEE]));
    pages_and_searches(app).await;
}

/// Une liste annonce son total, même quand elle n'en montre qu'une page.
async fn pages_and_searches(app: &mut App) {
    for (path, count, total) in [
        ("/comptes", 2, "2"),
        ("/comptes?size=1", 1, "2"),
        ("/comptes?size=1&page=1", 1, "2"),
        ("/comptes?page=9", 0, "2"),
        ("/comptes?search=MEMBRE", 1, "1"),
        // `%` et `_` sont des lettres comme les autres.
        ("/comptes?search=%25", 0, "0"),
        ("/comptes?search=_", 0, "0"),
        ("/groupes", 1, "1"),
        ("/groupes?search=Vend&size=0", 1, "1"),
        ("/groupes?search=autre", 0, "0"),
        ("/groupes?page=18446744073709551615", 0, "1"),
    ] {
        let (status, found) = app.call("GET", path, Value::Null).await;
        let found = (status, found.as_array().unwrap().len(), app.total.as_str());
        assert_eq!(found, (200, count, total), "{path}");
    }
}

/// Un membre ne peut ni lire ni changer les droits, même les siens.
async fn refuses_a_member(app: &mut App, account: &str) {
    let rights = json!({ "permissions": [SEE] });
    let own = format!("{account}/droits");
    for (method, path, body) in [
        ("GET", "/droits", Value::Null),
        ("GET", "/groupes", Value::Null),
        ("POST", "/groupes", sellers()),
        ("PUT", "/groupes/vendeurs/droits", rights.clone()),
        ("DELETE", "/groupes/vendeurs", Value::Null),
        ("GET", account, Value::Null),
        ("PUT", own.as_str(), rights),
    ] {
        assert_eq!(app.call(method, path, body).await.0, 403, "{method} {path}");
    }
}

/// Un droit propre au compte reste quand le groupe disparaît.
async fn leaves_a_deleted_group(app: &mut App, account: &str) {
    let direct = json!({ "permissions": [ADD] });
    let own = format!("{account}/droits");
    let (status, member) = app.call("PUT", &own, direct).await;
    let origins = (&member["permissions"], &member["direct_permissions"]);
    assert_eq!(
        (status, origins),
        (200, (&json!([ADD, SEE]), &json!([ADD])))
    );
    assert_eq!(app.call("GET", account, Value::Null).await.1, member);
    let (_, accounts) = app.call("GET", "/comptes", Value::Null).await;
    let mut listed = accounts.as_array().unwrap().iter();
    let listed = listed.find(|listed| listed["id"] == member["id"]);
    assert_eq!(listed.unwrap()["permissions"], json!([ADD, SEE]));
    let deleted = app.call("DELETE", "/groupes/vendeurs", Value::Null);
    assert_eq!(deleted.await.0, 204);
    // Recréé avec le même nom, il ne retrouve pas ses anciens membres.
    let (_, again) = app.call("POST", "/groupes", sellers()).await;
    assert_eq!(again["members"], json!(0));
}

async fn refuses_wrong_groups(app: &mut App) {
    let (_, scopes) = app.call("GET", "/droits", Value::Null).await;
    assert_eq!(
        scopes,
        json!([
            { "title": "Produits", "permissions": [SEE, ADD] },
            { "title": "Catégories", "permissions": [CHANGE_CATEGORIES] },
        ])
    );
    for (name, permission) in [
        ("admin", SEE),
        ("Vendeurs", SEE),
        ("", SEE),
        ("vendeurs", "catalogue.produits.tout"),
    ] {
        let group = json!({ "name": name, "permissions": [permission] });
        assert_eq!(app.call("POST", "/groupes", group).await.0, 422, "{name}");
    }
    let none = json!({ "permissions": [] });
    for path in ["/groupes/inconnu/droits", "/comptes/999/droits"] {
        assert_eq!(app.call("PUT", path, none.clone()).await.0, 404, "{path}");
    }
    let unknown = app.call("DELETE", "/groupes/admin", Value::Null);
    assert_eq!(unknown.await.0, 404);
    assert_eq!(
        app.call("GET", "/groupes", Value::Null).await,
        (200, json!([]))
    );
}

/// Droits vus par une session.
async fn permissions(app: &mut App, session: &str) -> Value {
    session.clone_into(&mut app.cookie);
    app.call("GET", "/moi", Value::Null).await.1["permissions"].clone()
}

/// Code de l'intervalle demandé, comme le ferait un téléphone.
fn code(secret: &str, offset: i64) -> String {
    let remaining = 30 - std::time::UNIX_EPOCH.elapsed().unwrap().as_secs() % 30;
    // Un code calculé juste avant un changement d'intervalle arriverait trop tard.
    if remaining < 10 {
        std::thread::sleep(std::time::Duration::from_secs(remaining));
    }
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
    let (secret, recovery) = enrol_and_close_others(app).await;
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

/// Une session ouverte ailleurs avant la protection est fermée, pas celle qui l'active.
async fn enrol_and_close_others(app: &mut App) -> (String, String) {
    let current = std::mem::take(&mut app.cookie);
    assert_eq!(app.login("ada@exemple.fr", PASSWORD).await, 200);
    let elsewhere = std::mem::replace(&mut app.cookie, current);
    let enrolled = enrol(app).await;
    let current = std::mem::replace(&mut app.cookie, elsewhere);
    assert_eq!(app.call("GET", "/moi", Value::Null).await.0, 401);
    app.cookie = current;
    assert_eq!(app.call("GET", "/moi", Value::Null).await.0, 200);
    enrolled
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

/// Dossier où l'application écrit ses messages au lieu de les envoyer.
struct Mailbox(tempfile::TempDir);

impl Mailbox {
    fn open(database: &DatabaseConnection, settings: Settings) -> (App, Self) {
        let directory = tempfile::tempdir().unwrap();
        let mailer = Mailer::to_directory(directory.path().to_owned()).unwrap();
        let accounts = Accounts::new(database.clone(), settings).with_mailer(mailer);
        (App::serve(accounts), Self(directory))
    }

    fn files(&self) -> Vec<PathBuf> {
        let Ok(files) = std::fs::read_dir(self.0.path().join(imbolo_mail::DIRECTORY)) else {
            return Vec::new();
        };
        let paths = files.map(|file| file.unwrap().path());
        paths
            .filter(|path| path.extension().is_some_and(|name| name == "txt"))
            .collect()
    }

    /// Attend un message adressé à `to`, le retire et rend son jeton.
    async fn token(&self, to: &str) -> String {
        let message = self.message(to).await;
        let token = message.split_once("?jeton=").unwrap().1;
        token.split_whitespace().next().unwrap().to_owned()
    }

    /// Attend un message adressé à `to` et le retire.
    async fn message(&self, to: &str) -> String {
        for _ in 0..500 {
            for file in self.files() {
                let message = std::fs::read_to_string(&file).unwrap();
                if message.contains(to) {
                    std::fs::remove_file(file).unwrap();
                    return message;
                }
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("aucun message pour {to}");
    }
}

/// Envoie un choix de mot de passe et rend le code de la réponse.
async fn choose(app: &mut App, token: &str, password: &str) -> u16 {
    let choice = json!({ "token": token, "password": password });
    app.call("POST", "/mot-de-passe/choix", choice).await.0
}

/// Une adresse est prouvée avant la création du compte, et un lien ne sert qu'une fois.
async fn confirms_addresses(database: &DatabaseConnection) {
    let (mut app, mailbox) = Mailbox::open(database, open());
    let address = json!({ "email": "eve@exemple.fr" });
    let asked = app.call("POST", "/inscription", address).await;
    assert_eq!(asked, (202, Value::Null));
    let token = mailbox.token("eve@exemple.fr").await;
    assert_eq!(app.login("eve@exemple.fr", PASSWORD).await, 401);
    // Un mot de passe refusé n'use pas le lien.
    for (token, password, expected) in [
        (token.as_str(), "court", 422),
        ("faux", PASSWORD, 404),
        (&token, PASSWORD, 204),
        (&token, PASSWORD, 404),
    ] {
        assert_eq!(choose(&mut app, token, password).await, expected);
    }
    assert_eq!(app.login("eve@exemple.fr", PASSWORD).await, 200);
    replaces_a_forgotten_password(&mut app, &mailbox).await;
}

/// Le nouveau mot de passe ferme les sessions ouvertes.
async fn replaces_a_forgotten_password(app: &mut App, mailbox: &Mailbox) {
    let session = app.cookie.clone();
    let address = json!({ "email": "eve@exemple.fr" });
    app.call("POST", "/mot-de-passe/oubli", address).await;
    let token = mailbox.token("eve@exemple.fr").await;
    let new = "une phrase retrouvée";
    assert_eq!(choose(app, &token, new).await, 204);
    app.cookie = session;
    assert_eq!(app.call("GET", "/moi", Value::Null).await.0, 401);
    assert_eq!(app.login("eve@exemple.fr", PASSWORD).await, 401);
    assert_eq!(app.login("eve@exemple.fr", new).await, 200);
}

/// MySQL juge égales deux adresses qui ne diffèrent que par « ß » ou un accent. Le lien de l'une
/// ne doit pas changer le mot de passe de l'autre.
async fn distinguishes_similar_addresses(database: &DatabaseConnection) {
    let (victim, similar) = ("zoe@strasse.exemple.fr", "zoé@straße.exemple.fr");
    let mut app = App::new(database.clone(), open());
    let account = json!({ "email": victim, "password": PASSWORD });
    assert_eq!(app.call("POST", "/inscription", account).await.0, 201);

    let (mut app, mailbox) = Mailbox::open(database, open());
    let address = json!({ "email": similar });
    let asked = app.call("POST", "/mot-de-passe/oubli", address.clone());
    assert_eq!(asked.await.0, 202);
    app.call("POST", "/inscription", address).await;
    let token = mailbox.token(similar).await;
    // Seule l'inscription a envoyé un message : l'adresse n'a pas de compte.
    assert_eq!(mailbox.files(), Vec::<PathBuf>::new());
    choose(&mut app, &token, "une phrase de voleur").await;
    assert_eq!(app.login(victim, "une phrase de voleur").await, 401);
    assert_eq!(app.login(victim, PASSWORD).await, 200);
}

async fn memory() -> DatabaseConnection {
    let mut options = imbolo_data::sea_orm::ConnectOptions::new("sqlite::memory:");
    options.max_connections(1);
    let database = Database::connect(options).await.unwrap();
    let migrator = Migrator::new("auth", Kind::Sqlite, imbolo_auth::migrations);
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
    let mut app = App::new(memory().await, open());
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
        ..open()
    };
    let database = memory().await;
    let mut app = App::new(database.clone(), settings);
    for (email, password) in [
        ("ada", PASSWORD),
        ("ada@x", PASSWORD),
        ("a@x.fr", "court"),
        // Un message partirait vers l'adresse entre chevrons.
        ("x<ada@exemple.fr>", PASSWORD),
        ("bob@x.fr,ada@exemple.fr", PASSWORD),
    ] {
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

    let mut app = App::new(database.clone(), Settings::default());
    let account = json!({ "email": "bob@exemple.fr", "password": PASSWORD });
    assert_eq!(
        app.call("POST", "/inscription", account.clone()).await.0,
        403
    );
    let state = app.call("GET", "/inscription", Value::Null).await;
    assert_eq!(state, (200, json!({ "open": false, "by_message": false })));

    // Un administrateur, et lui seul, crée encore des comptes.
    assert_eq!(app.call("POST", "/comptes", account.clone()).await.0, 401);
    assert_eq!(app.login("ada@exemple.fr", PASSWORD).await, 200);
    assert_eq!(app.call("POST", "/comptes", account.clone()).await.0, 403);
    let insert = "INSERT INTO auth_roles (account_id, name) VALUES (1, 'admin')";
    database.execute_unprepared(insert).await.unwrap();
    for (body, expected) in [
        (json!({ "email": "bob@exemple.fr" }), 422),
        (
            json!({ "email": "bob@exemple.fr", "password": "court" }),
            422,
        ),
        (account.clone(), 201),
        (account, 409),
    ] {
        let (status, answer) = app.call("POST", "/comptes", body).await;
        assert_eq!(status, expected, "{answer}");
    }
    assert_eq!(app.login("bob@exemple.fr", PASSWORD).await, 200);
    let me = app.call("GET", "/moi", Value::Null).await;
    assert_eq!(me.1["roles"], json!([]));

    // Avec les messages, la personne choisit elle-même son mot de passe.
    let (mut app, mailbox) = Mailbox::open(&database, Settings::default());
    assert_eq!(app.login("ada@exemple.fr", PASSWORD).await, 200);
    let invited = json!({ "email": "eve@exemple.fr" });
    assert_eq!(app.call("POST", "/comptes", invited).await.0, 201);
    let token = mailbox.token("eve@exemple.fr").await;
    let choice = json!({ "token": token, "password": PASSWORD });
    assert_eq!(app.call("POST", "/mot-de-passe/choix", choice).await.0, 204);
    assert_eq!(app.login("eve@exemple.fr", PASSWORD).await, 200);
}

#[tokio::test]
async fn repond_pareil_que_le_compte_existe_ou_non() {
    let database = memory().await;
    let mut app = App::new(database.clone(), open());
    let account = json!({ "email": "ada@exemple.fr", "password": PASSWORD });
    app.call("POST", "/inscription", account).await;

    let (mut app, mailbox) = Mailbox::open(&database, open());
    let known = json!({ "email": "ada@exemple.fr" });
    let unknown = json!({ "email": "bob@exemple.fr" });
    for path in ["/mot-de-passe/oubli", "/inscription"] {
        let answer = app.call("POST", path, unknown.clone()).await;
        assert_eq!(answer, (202, Value::Null), "{path}");
        assert_eq!(app.call("POST", path, known.clone()).await, answer);
        // La personne concernée l'apprend, elle seule.
        mailbox.token("ada@exemple.fr").await;
    }
    // Une adresse inconnue ne reçoit que la réponse à son inscription.
    mailbox.token("bob@exemple.fr").await;
    assert_eq!(mailbox.files(), Vec::<PathBuf>::new());
}

#[tokio::test]
async fn ecrit_dans_la_langue_du_compte_puis_de_la_demande() {
    let database = memory().await;
    let mut app = App::new(database.clone(), open());
    for (email, language) in [("ada@exemple.fr", "en"), ("bob@exemple.fr", "fr")] {
        let account = json!({ "email": email, "password": PASSWORD });
        app.call("POST", "/inscription", account).await;
        app.login(email, PASSWORD).await;
        let chosen = json!({ "language": language, "zone": null });
        assert_eq!(app.call("PUT", "/preferences", chosen).await.0, 200);
    }
    let (mut app, mailbox) = Mailbox::open(&database, open());
    let english = ["Hello,", "It works only once", "If you did not request"];
    let french = ["Bonjour,", "Il fonctionne une seule", "Si vous n'avez rien"];
    for (browser, email, expected, first) in [
        ("fr", "ada@exemple.fr", english, "An account exists"),
        ("en", "bob@exemple.fr", french, "Un compte existe"),
        ("en", "eve@exemple.fr", english, "To confirm this address"),
        (
            "fr",
            "luc@exemple.fr",
            french,
            "Pour confirmer cette adresse",
        ),
    ] {
        app.language = browser;
        let address = json!({ "email": email });
        assert_eq!(app.call("POST", "/inscription", address).await.0, 202);
        let message = mailbox.message(email).await;
        assert!(message.contains(first), "{message}");
        assert!(
            expected.iter().all(|text| message.contains(text)),
            "{message}"
        );
        assert!(message.contains("?jeton="), "{message}");
    }
}

#[tokio::test]
async fn limite_les_messages_et_oublie_les_liens_apres_un_changement() {
    let database = memory().await;
    let mut app = App::new(database.clone(), open());
    let account = json!({ "email": "ada@exemple.fr", "password": PASSWORD });
    app.call("POST", "/inscription", account).await;

    let (mut app, mailbox) = Mailbox::open(&database, open());
    let address = json!({ "email": "ada@exemple.fr" });
    let path = "/mot-de-passe/oubli";
    assert_eq!(app.call("POST", path, address.clone()).await.0, 202);
    let token = mailbox.token("ada@exemple.fr").await;
    app.login("ada@exemple.fr", PASSWORD).await;
    let new = "une autre phrase longue";
    let change = json!({ "current": PASSWORD, "new": new });
    assert_eq!(app.call("PUT", "/mot-de-passe", change).await.0, 204);
    let choice = json!({ "token": token, "password": PASSWORD });
    let refused = app.call("POST", "/mot-de-passe/choix", choice).await;
    assert_eq!(refused.0, 404);

    for _ in 0..4 {
        assert_eq!(app.call("POST", path, address.clone()).await.0, 202);
    }
    assert_eq!(app.call("POST", path, address.clone()).await.0, 429);
    // Un autre client peut demander, sans remplir la boîte de la personne.
    app.client = 2;
    assert_eq!(app.call("POST", path, address).await.0, 202);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(mailbox.files().len() <= 2);
}

/// Le mot de passe est connu d'un tiers : ses codes faux sont comptés, d'où qu'ils viennent.
#[tokio::test]
async fn freine_les_codes_faux_de_toutes_les_adresses() {
    let mut app = App::new(memory().await, open());
    let account = json!({ "email": "ada@exemple.fr", "password": PASSWORD });
    app.call("POST", "/inscription", account).await;
    app.login("ada@exemple.fr", PASSWORD).await;
    let (secret, recovery) = enrol(&mut app).await;
    let mut answers = Vec::new();
    for client in 10..31 {
        app.client = client;
        let (status, _) = app.call("POST", "/connexion", login_with("000000")).await;
        answers.push(status);
    }
    assert_eq!(answers[..20], [401; 20]);
    assert_eq!(answers[20], 429);
    app.client = 40;
    let right = login_with(&code(&secret, 0));
    assert_eq!(app.call("POST", "/connexion", right).await.0, 429);
    // La personne garde un accès : ses codes de secours ne se devinent pas.
    let rescue = login_with(&recovery);
    assert_eq!(app.call("POST", "/connexion", rescue).await.0, 200);
}

#[tokio::test]
async fn limite_les_inscriptions_d_une_adresse() {
    let mut app = App::new(memory().await, open());
    let account = json!({ "email": "ada@exemple.fr", "password": "court" });
    for _ in 0..20 {
        let refused = app.call("POST", "/inscription", account.clone()).await;
        assert_eq!(refused.0, 422);
    }
    assert_eq!(
        app.call("POST", "/inscription", account.clone()).await.0,
        429
    );
    app.client = 2;
    assert_eq!(app.call("POST", "/inscription", account).await.0, 422);
}
