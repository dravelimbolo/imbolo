//! Parcours complet avec un faux fournisseur local.

#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
use axum::body::Body;
use axum::extract::State;
use axum::http::{Request, StatusCode, header};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use imbolo_data::Kind;
use imbolo_data::migration::Migrator;
use imbolo_data::sea_orm::Database;
use imbolo_runtime::access::Guard;
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use reqwest::Url;
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt;

use super::config::Protocol;
use super::*;
use crate::accounts::Settings;

const CLIENT_ID: &str = "application";

/// Fournisseur dont chaque test choisit les réponses.
struct Fake {
    address: String,
    key: Vec<u8>,
    keys: Value,
    /// Valeurs qui remplacent celles d'un jeton correct.
    changes: Value,
    algorithm: Algorithm,
    /// Reçus à l'adresse d'autorisation, comme dans un navigateur.
    nonce: String,
    code_challenge: String,
}

type Shared = Arc<Mutex<Fake>>;

fn new_key() -> (Vec<u8>, Value) {
    let algorithm = &ECDSA_P256_SHA256_FIXED_SIGNING;
    let key = EcdsaKeyPair::generate_pkcs8(algorithm, &SystemRandom::new()).unwrap();
    let pair = EcdsaKeyPair::from_pkcs8(algorithm, key.as_ref()).unwrap();
    let public = pair.public_key().as_ref();
    let part = |bytes: &[u8]| URL_SAFE_NO_PAD.encode(bytes);
    let (x, y) = (part(&public[1..33]), part(&public[33..65]));
    let jwk = json!({ "kty": "EC", "crv": "P-256", "kid": "cle", "x": x, "y": y });
    (key.as_ref().to_vec(), json!({ "keys": [jwk] }))
}

async fn discovery(State(fake): State<Shared>) -> Json<Value> {
    let address = fake.lock().unwrap().address.clone();
    Json(json!({
        "issuer": address,
        "authorization_endpoint": format!("{address}/autoriser"),
        "token_endpoint": format!("{address}/login/oauth/access_token"),
        "jwks_uri": format!("{address}/cles"),
    }))
}

/// Refuse un vérificateur PKCE qui ne correspond pas à la demande.
async fn exchange(
    State(fake): State<Shared>,
    Form(form): Form<HashMap<String, String>>,
) -> std::result::Result<Json<Value>, StatusCode> {
    let fake = fake.lock().unwrap();
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(&form["code_verifier"]));
    if challenge != fake.code_challenge || form["code"] != "bon" || form["client_secret"] != "s" {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut claims = json!({
        "iss": fake.address, "aud": CLIENT_ID, "sub": "42", "exp": now() + 300,
        "nonce": fake.nonce, "email": "Ada@Exemple.fr", "email_verified": true,
    });
    for (name, value) in fake.changes.as_object().unwrap() {
        claims[name] = value.clone();
    }
    let mut header = Header::new(fake.algorithm);
    header.kid = Some("cle".to_owned());
    let key = match fake.algorithm {
        Algorithm::HS256 => EncodingKey::from_secret(b"s"),
        _ => EncodingKey::from_ec_der(&fake.key),
    };
    let token = encode(&header, &claims, &key).unwrap();
    Ok(Json(json!({ "access_token": "acces", "id_token": token })))
}

async fn keys(State(fake): State<Shared>) -> Json<Value> {
    Json(fake.lock().unwrap().keys.clone())
}

async fn start() -> Shared {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (key, keys_document) = new_key();
    let fake = Arc::new(Mutex::new(Fake {
        address: format!("http://{}", listener.local_addr().unwrap()),
        key,
        keys: keys_document,
        changes: json!({}),
        algorithm: Algorithm::ES256,
        nonce: String::new(),
        code_challenge: String::new(),
    }));
    let emails = json!([
        { "email": "autre@exemple.fr", "primary": false, "verified": true },
        { "email": "grace@exemple.fr", "primary": true, "verified": true },
    ]);
    let router = Router::new()
        .route("/.well-known/openid-configuration", get(discovery))
        .route("/login/oauth/access_token", post(exchange))
        .route("/cles", get(keys))
        .route("/user", get(|| async { Json(json!({ "id": 7 })) }))
        .route("/user/emails", get(|| async { Json(emails) }))
        .with_state(Arc::clone(&fake));
    tokio::spawn(async move { axum::serve(listener, router).await });
    fake
}

struct Scene {
    fake: Shared,
    accounts: Accounts,
    _directory: TempDir,
}

impl Scene {
    async fn new(settings: Settings) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let url = format!("sqlite://{}/auth.db?mode=rwc", directory.path().display());
        let database = Database::connect(url).await.unwrap();
        let migrator = Migrator::new("auth", Kind::Sqlite, crate::migrations);
        migrator.apply(&database).await.unwrap();
        let fake = start().await;
        let address = fake.lock().unwrap().address.clone();
        let provider = |name: &str, protocol| Provider {
            name: name.to_owned(),
            client_id: CLIENT_ID.to_owned(),
            client_secret: "s".to_owned(),
            redirect_url: format!("https://exemple.fr/auth/externe/{name}/retour"),
            protocol,
        };
        let open_id = Protocol::OpenId {
            issuer: address.clone(),
        };
        let github = Protocol::GitHub {
            site: address.clone(),
            api: address,
        };
        let mut accounts = Accounts::new(database, settings);
        let providers = vec![provider("entreprise", open_id), provider("github", github)];
        accounts.providers = Providers(OnceLock::from(Ok(providers)));
        Self {
            fake,
            accounts,
            _directory: directory,
        }
    }

    /// Va chez le fournisseur et rend la valeur `state`.
    async fn depart(&self, provider: &str, account_id: Option<i64>) -> String {
        let departure = self.accounts.depart(provider, account_id).await.unwrap();
        let url = Url::parse(&departure.url).unwrap();
        let query: HashMap<_, _> = url.query_pairs().into_owned().collect();
        assert_eq!(query["code_challenge_method"], "S256");
        assert_eq!(query["state"], departure.state);
        let mut fake = self.fake.lock().unwrap();
        fake.nonce.clone_from(&query["nonce"]);
        fake.code_challenge.clone_from(&query["code_challenge"]);
        departure.state
    }

    async fn sign_in(&self, provider: &str, account_id: Option<i64>) -> Result<Session> {
        let state = self.depart(provider, account_id).await;
        let cookie = Some(state.clone());
        self.accounts.arrive(provider, "bon", &state, cookie).await
    }

    async fn refusal(&self) -> ErrorKind {
        self.sign_in("entreprise", None).await.err().unwrap().kind
    }

    async fn email(&self, id: i64) -> String {
        self.accounts.store.find(id).await.unwrap().unwrap().email
    }

    fn change(&self, changes: Value) {
        self.fake.lock().unwrap().changes = changes;
    }
}

#[tokio::test]
async fn retrouve_le_meme_compte_a_chaque_connexion() {
    let scene = Scene::new(Settings::default()).await;
    let first = scene.sign_in("entreprise", None).await.ok().unwrap();
    assert_eq!(scene.email(first.identity.id).await, "ada@exemple.fr");
    let opened = scene.accounts.authenticate(&first.token).await.unwrap();
    assert_eq!(opened.id, first.identity.id);
    // L'identifiant du fournisseur fait foi, pas l'adresse.
    scene.change(json!({ "email": "nouvelle@exemple.fr" }));
    let second = scene.sign_in("entreprise", None).await.ok().unwrap();
    assert_eq!(second.identity.id, first.identity.id);
    let github = scene.sign_in("github", None).await.ok().unwrap();
    assert_eq!(scene.email(github.identity.id).await, "grace@exemple.fr");
}

#[tokio::test]
async fn refuse_un_retour_etranger_ou_rejoue() {
    let scene = Scene::new(Settings::default()).await;
    let arrive = async |provider: &str, code: &str, state: &str, cookie: Option<&str>| {
        let cookie = cookie.map(str::to_owned);
        let session = scene.accounts.arrive(provider, code, state, cookie).await;
        session.err().map(|error| error.kind)
    };
    let state = scene.depart("entreprise", None).await;
    let forbidden = Some(ErrorKind::Forbidden);
    assert_eq!(arrive("entreprise", "bon", &state, None).await, forbidden);
    assert_eq!(
        arrive("entreprise", "bon", &state, Some("x")).await,
        forbidden
    );
    assert_eq!(arrive("entreprise", "bon", "x", Some("x")).await, forbidden);
    assert_eq!(
        arrive("entreprise", "bon", &state, Some(&state)).await,
        None
    );
    assert_eq!(
        arrive("entreprise", "bon", &state, Some(&state)).await,
        forbidden
    );

    let state = scene.depart("entreprise", None).await;
    assert_eq!(
        arrive("github", "bon", &state, Some(&state)).await,
        forbidden
    );
    let state = scene.depart("entreprise", None).await;
    let refused = arrive("entreprise", "faux", &state, Some(&state)).await;
    assert_eq!(refused, Some(ErrorKind::Unavailable));
}

#[tokio::test]
async fn refuse_un_jeton_incorrect() {
    let scene = Scene::new(Settings::default()).await;
    for changes in [
        json!({ "nonce": "autre" }),
        json!({ "nonce": null }),
        json!({ "aud": "autre" }),
        json!({ "iss": "https://autre.exemple.fr" }),
        json!({ "exp": now() - 300 }),
    ] {
        scene.change(changes.clone());
        assert_eq!(scene.refusal().await, ErrorKind::Unavailable, "{changes}");
    }
    scene.change(json!({}));
    scene.fake.lock().unwrap().algorithm = Algorithm::HS256;
    assert_eq!(scene.refusal().await, ErrorKind::Unavailable);
    scene.fake.lock().unwrap().algorithm = Algorithm::ES256;
    // Signature d'une autre clé, sous le même nom.
    let expected = scene.fake.lock().unwrap().key.clone();
    scene.fake.lock().unwrap().key = new_key().0;
    assert_eq!(scene.refusal().await, ErrorKind::Unavailable);
    // Le même parcours réussit dès que tout est correct.
    scene.fake.lock().unwrap().key = expected;
    assert!(scene.sign_in("entreprise", None).await.is_ok());
}

#[tokio::test]
async fn ne_relie_un_compte_existant_que_s_il_est_ouvert() {
    let scene = Scene::new(Settings::default()).await;
    let password = "une phrase assez longue".to_owned();
    let owner = scene.accounts.create("ada@exemple.fr", password, &[]).await;
    let owner = owner.unwrap();
    scene.change(json!({ "email_verified": false }));
    assert_eq!(scene.refusal().await, ErrorKind::Forbidden);
    scene.change(json!({}));
    assert_eq!(scene.refusal().await, ErrorKind::Conflict);

    let linked = scene.sign_in("entreprise", Some(owner.id)).await;
    assert_eq!(linked.ok().unwrap().identity.id, owner.id);
    let again = scene.sign_in("entreprise", None).await.ok().unwrap();
    assert_eq!(again.identity.id, owner.id);

    // Une identité déjà reliée ne passe pas à un autre compte.
    let other = scene.sign_in("github", None).await.ok().unwrap();
    let stolen = scene.sign_in("entreprise", Some(other.identity.id)).await;
    assert_eq!(stolen.err().unwrap().kind, ErrorKind::Conflict);
}

#[tokio::test]
async fn respecte_la_fermeture_des_inscriptions() {
    let settings = Settings {
        open_registration: false,
        ..Settings::default()
    };
    let scene = Scene::new(settings).await;
    assert_eq!(scene.refusal().await, ErrorKind::Forbidden);
}

/// Appels par les vraies routes, avec les cookies d'un navigateur.
struct Browser {
    router: Router,
    cookies: HashMap<String, String>,
}

struct Reply {
    status: u16,
    location: String,
    body: Value,
}

impl Browser {
    fn new(accounts: Accounts) -> Self {
        let accounts = Arc::new(accounts);
        let verifier = Arc::clone(&accounts);
        let guard = Guard::new(move |token| {
            let accounts = Arc::clone(&verifier);
            async move { accounts.authenticate(&token).await }
        });
        Self {
            router: crate::routes(accounts).into_router(guard),
            cookies: HashMap::new(),
        }
    }

    async fn call(&mut self, method: &str, path: &str) -> Reply {
        self.send(method, path, Value::Null).await
    }

    async fn send(&mut self, method: &str, path: &str, body: Value) -> Reply {
        let cookies: Vec<_> = self
            .cookies
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        let request = Request::builder().method(method).uri(path);
        let request = request.header(header::COOKIE, cookies.join("; "));
        let request = request.header(header::CONTENT_TYPE, "application/json");
        let request = request.body(Body::from(body.to_string())).unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        for cookie in response.headers().get_all(header::SET_COOKIE) {
            let pair = cookie.to_str().unwrap().split(';').next().unwrap();
            let (name, value) = pair.split_once('=').unwrap();
            self.cookies.insert(name.to_owned(), value.to_owned());
        }
        self.cookies.retain(|_, value| !value.is_empty());
        let location = response.headers().get(header::LOCATION);
        let location = location
            .map_or("", |value| value.to_str().unwrap())
            .to_owned();
        let status = response.status().as_u16();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body = serde_json::from_slice(&body).unwrap_or(Value::Null);
        Reply {
            status,
            location,
            body,
        }
    }

    /// Suit le fournisseur, qui ajoute ses propres paramètres au retour.
    async fn come_back(&mut self, fake: &Shared, url: &str) -> Reply {
        let query: HashMap<_, _> = Url::parse(url)
            .unwrap()
            .query_pairs()
            .into_owned()
            .collect();
        {
            let mut fake = fake.lock().unwrap();
            fake.nonce.clone_from(&query["nonce"]);
            fake.code_challenge.clone_from(&query["code_challenge"]);
        }
        let state = &query["state"];
        let path = format!("/externe/entreprise/retour?code=bon&state={state}&scope=openid&iss=x");
        self.call("GET", &path).await
    }
}

const SESSION: &str = "__Host-session";
const SIGN_IN: &str = "__Host-connexion";

#[tokio::test]
async fn ouvre_une_session_dans_le_navigateur() {
    let scene = Scene::new(Settings::default()).await;
    let mut browser = Browser::new(scene.accounts);
    let departure = browser.call("GET", "/externe/entreprise").await;
    assert_eq!(departure.status, 303);
    assert!(browser.cookies.contains_key(SIGN_IN));
    let back = browser.come_back(&scene.fake, &departure.location).await;
    assert_eq!((back.status, back.location.as_str()), (303, "/"));
    assert!(!browser.cookies.contains_key(SIGN_IN));
    assert_eq!(browser.call("GET", "/api/v1/moi").await.status, 200);

    // Une nouvelle connexion ferme la session précédente.
    let first = browser.cookies[SESSION].clone();
    let departure = browser.call("GET", "/externe/entreprise").await;
    browser.come_back(&scene.fake, &departure.location).await;
    let second = browser.cookies.insert(SESSION.to_owned(), first).unwrap();
    assert_eq!(browser.call("GET", "/api/v1/moi").await.status, 401);
    browser.cookies.insert(SESSION.to_owned(), second);
    assert_eq!(browser.call("GET", "/api/v1/moi").await.status, 200);
}

/// Un site hostile peut faire suivre un lien : cela ne doit rien relier.
#[tokio::test]
async fn un_simple_lien_ne_relie_pas_le_compte_ouvert() {
    let scene = Scene::new(Settings::default()).await;
    let victim = scene.sign_in("github", None).await.ok().unwrap();
    let mut browser = Browser::new(scene.accounts);
    browser.cookies.insert(SESSION.to_owned(), victim.token);
    let departure = browser.call("GET", "/externe/entreprise").await;
    browser.come_back(&scene.fake, &departure.location).await;
    let opened = browser.call("GET", "/api/v1/moi").await.body;
    assert_ne!(opened["id"], json!(victim.identity.id));
}

/// Une session volée ne suffit pas à créer un accès durable, et le propriétaire peut le retirer.
#[tokio::test]
async fn relie_et_retire_un_fournisseur_avec_le_mot_de_passe() {
    let scene = Scene::new(Settings::default()).await;
    let password = "une phrase assez longue";
    let owner = scene
        .accounts
        .create("eve@exemple.fr", password.to_owned(), &[]);
    let owner = owner.await.unwrap().id;
    let session = scene.accounts.open_session(owner, None).await.ok().unwrap();
    let mut browser = Browser::new(scene.accounts);
    let (link, unlink) = (
        "/api/v1/externe/entreprise/liaison",
        "/api/v1/externe/entreprise/retrait",
    );
    let proof = |password: &str| json!({ "password": password });
    let list = "/api/v1/externe/liaisons";
    assert_eq!(
        browser.send("POST", link, proof(password)).await.status,
        401
    );
    browser.cookies.insert(SESSION.to_owned(), session.token);
    assert_eq!(browser.send("POST", link, json!({})).await.status, 422);
    assert_eq!(browser.send("POST", link, proof("faux")).await.status, 401);
    assert_eq!(browser.call("GET", list).await.body, json!([]));

    let departure = browser.send("POST", link, proof(password)).await;
    let url = departure.body["url"].as_str().unwrap().to_owned();
    assert_eq!(browser.come_back(&scene.fake, &url).await.status, 303);
    let opened = browser.call("GET", "/api/v1/moi").await.body;
    assert_eq!(opened["id"], json!(owner));
    assert_eq!(browser.call("GET", list).await.body, json!(["entreprise"]));

    assert_eq!(
        browser.send("POST", unlink, proof("faux")).await.status,
        401
    );
    for expected in [204, 404] {
        let removed = browser.send("POST", unlink, proof(password)).await;
        assert_eq!(removed.status, expected);
    }
    assert_eq!(browser.call("GET", list).await.body, json!([]));
}

/// Une liaison commencée avant le changement de mot de passe ne lui survit pas.
#[tokio::test]
async fn un_nouveau_mot_de_passe_annule_les_liaisons_commencees() {
    let scene = Scene::new(Settings::default()).await;
    let password = "une phrase assez longue".to_owned();
    let owner = scene.accounts.create("eve@exemple.fr", password, &[]);
    let owner = owner.await.unwrap().id;
    let state = scene.depart("entreprise", Some(owner)).await;
    let store = &scene.accounts.store;
    let changed = store.replace_password(owner, "autre".to_owned(), None);
    assert!(changed.await.unwrap());
    let cookie = Some(state.clone());
    let refused = scene.accounts.arrive("entreprise", "bon", &state, cookie);
    assert_eq!(refused.await.err().unwrap().kind, ErrorKind::Forbidden);
}
