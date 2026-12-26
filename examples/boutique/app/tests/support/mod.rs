//! Accès à l'application testée.
//!
//! `BASE_URL` vise une application déjà lancée. Sans elle, chaque test démarre
//! la sienne.

#![allow(dead_code)]

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use reqwest::redirect::Policy;
use reqwest::{Client, Method, RequestBuilder, Response};
use serde_json::Value;
use tempfile::TempDir;
use tokio::sync::Mutex;
use uuid::Uuid;

pub struct App {
    url: String,
    client: Client,
    administrator: (String, String),
    cookie: Option<String>,
    process: Option<Child>,
    /// Dossier où l'application écrit ses messages, au lieu de les envoyer.
    messages: PathBuf,
    data: Option<TempDir>,
}

/// Réponse à un navigateur.
pub struct Page {
    pub status: u16,
    /// Adresse d'une redirection, vide sinon.
    pub location: String,
    pub body: String,
    /// Session ouverte ou fermée par la réponse.
    cookie: Option<String>,
}

impl Drop for App {
    fn drop(&mut self) {
        if let Some(process) = &mut self.process {
            let _ = process.kill();
            let _ = process.wait();
        }
    }
}

impl App {
    pub fn start() -> Self {
        // Une redirection est un résultat à vérifier, pas une étape à suivre.
        let client = Client::builder().redirect(Policy::none()).build().unwrap();
        if let Ok(url) = std::env::var("BASE_URL") {
            let variable = |name| std::env::var(name).unwrap_or_default();
            return Self {
                url,
                client,
                administrator: (variable("FW_ADMIN_EMAIL"), variable("FW_ADMIN_PASSWORD")),
                cookie: None,
                process: None,
                messages: Path::new(&variable("FW_DATA_DIR")).join("messages"),
                data: None,
            };
        }
        let data = TempDir::new().unwrap();
        // Un compte au hasard : aucun mot de passe connu ne peut atteindre une vraie base.
        let administrator = (Self::unique_email(), Uuid::new_v4().to_string());
        let mut process = Command::new(env!("CARGO_BIN_EXE_boutique"))
            .env("FW_ADDRESS", "127.0.0.1:0")
            .env("FW_DATA_DIR", data.path())
            .env("FW_AUTO_MIGRATE", "1")
            .env("FW_DEVELOPMENT", "1")
            .env("FW_ADMIN_EMAIL", &administrator.0)
            .env("FW_ADMIN_PASSWORD", &administrator.1)
            // Aucun message réel ne part d'un test.
            .env_remove("FW_MAIL_URL")
            .env_remove("FW_PUBLIC_URL")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        let output = process.stdout.take().unwrap();
        BufReader::new(output).read_line(&mut line).unwrap();
        let url = line.trim().trim_start_matches("écoute sur ").to_owned();
        Self {
            url,
            client,
            administrator,
            cookie: None,
            process: Some(process),
            messages: data.path().join("messages"),
            data: Some(data),
        }
    }

    /// Adresse de l'application, sans barre finale.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// En-tête `Cookie` de la session ouverte, vide sans session.
    pub fn session(&self) -> &str {
        self.cookie.as_deref().unwrap_or_default()
    }

    /// Adresse jamais utilisée, même si la base est conservée entre deux tests.
    pub fn unique_email() -> String {
        format!("{}@exemple.test", Uuid::new_v4().simple())
    }

    /// Fait créer un compte par l'administrateur, que l'inscription soit ouverte ou non.
    pub async fn register(&self, email: &str, password: &str) {
        let (address, secret) = &self.administrator;
        let url = format!("{}/api/v1/auth", self.url);
        let request = self.client.post(format!("{url}/connexion"));
        let opened = sign_in(request, address, secret).await;
        let Some(administrator) = cookie(&opened) else {
            panic!("connexion refusée : {}", opened.text().await.unwrap());
        };
        let account = serde_json::json!({ "email": email, "password": password });
        let request = self.client.post(format!("{url}/comptes")).json(&account);
        assert_eq!(send(request.header("cookie", administrator)).await.0, 201);
    }

    /// Connecte une nouvelle personne qui n'a que ces droits, comme `catalogue.produits.voir`.
    pub async fn login_as_member(&mut self, permissions: &[&str]) {
        let (email, password) = (Self::unique_email(), "une phrase assez longue");
        self.register(&email, password).await;
        assert_eq!(self.login(&email, password).await, 200);
        let me = self.get("/api/v1/auth/moi").await.1;
        self.login_as_administrator().await;
        let url = format!("/api/v1/auth/comptes/{}/droits", me["id"]);
        let body = serde_json::json!({ "permissions": permissions });
        assert_eq!(self.put(&url, body).await.0, 200);
        assert_eq!(self.login(&email, password).await, 200);
    }

    /// Attend un message adressé à `to`, le retire et rend le jeton de son lien.
    pub async fn token(&self, to: &str) -> String {
        for _ in 0..500 {
            for file in std::fs::read_dir(&self.messages).into_iter().flatten() {
                let path = file.unwrap().path();
                // D'autres tests peuvent utiliser la même application.
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                let is_complete = path.extension().is_some_and(|name| name == "txt");
                if is_complete && text.contains(to) {
                    std::fs::remove_file(path).unwrap();
                    let token = text.split_once("?jeton=").unwrap().1;
                    return token.split_whitespace().next().unwrap().to_owned();
                }
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("aucun message pour {to}");
    }

    /// Ouvre une session, conservée pour les requêtes suivantes. Rend le code de la réponse.
    pub async fn login(&mut self, email: &str, password: &str) -> u16 {
        let request = self.request(Method::POST, "/api/v1/auth/connexion");
        let response = sign_in(request, email, password).await;
        if let Some(cookie) = cookie(&response) {
            self.cookie = Some(cookie);
        }
        response.status().as_u16()
    }

    pub async fn login_as_administrator(&mut self) {
        let (email, password) = self.administrator.clone();
        assert_eq!(self.login(&email, &password).await, 200);
    }

    /// Redevient un visiteur sans compte.
    pub fn sign_out(&mut self) {
        self.cookie = None;
    }

    pub async fn get(&self, path: &str) -> (u16, Value) {
        send(self.request(Method::GET, path)).await
    }

    pub async fn delete(&self, path: &str) -> (u16, Value) {
        send(self.request(Method::DELETE, path)).await
    }

    pub async fn post(&self, path: &str, body: Value) -> (u16, Value) {
        send(self.request(Method::POST, path).json(&body)).await
    }

    pub async fn put(&self, path: &str, body: Value) -> (u16, Value) {
        send(self.request(Method::PUT, path).json(&body)).await
    }

    /// Envoie un contenu qui n'est pas du JSON, comme un fichier.
    pub async fn upload(
        &self,
        method: &str,
        path: &str,
        content_type: &str,
        content: Vec<u8>,
    ) -> (u16, Value) {
        let request = self.request(method.parse().unwrap(), path);
        send(request.header("content-type", content_type).body(content)).await
    }

    /// Lit un en-tête de la réponse, vide s'il est absent.
    pub async fn header(&self, path: &str, name: &str) -> String {
        let response = self.request(Method::GET, path).send().await.unwrap();
        let value = response.headers().get(name);
        value.map_or("", |value| value.to_str().unwrap()).to_owned()
    }

    /// Ouvre une page comme un navigateur.
    pub async fn page(&self, path: &str) -> Page {
        browse(self.request(Method::GET, path)).await
    }

    /// Envoie un formulaire comme un navigateur.
    pub async fn submit(&mut self, path: &str, fields: &[(&str, &str)]) -> Page {
        let page = browse(self.request(Method::POST, path).form(fields)).await;
        if page.cookie.is_some() {
            self.cookie.clone_from(&page.cookie);
        }
        page
    }

    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        let request = self.client.request(method, format!("{}{path}", self.url));
        match &self.cookie {
            Some(cookie) => request.header("cookie", cookie),
            None => request,
        }
    }
}

/// Une seule connexion à la fois.
///
/// Un essai en cours compte comme un échec, et les tests partagent parfois la même application :
/// ensemble, ils atteindraient la limite du compte administrateur.
async fn sign_in(request: RequestBuilder, email: &str, password: &str) -> Response {
    static TURN: Mutex<()> = Mutex::const_new(());
    let _turn = TURN.lock().await;
    let body = serde_json::json!({ "email": email, "password": password });
    request.json(&body).send().await.unwrap()
}

/// Rend le code et le corps, sous forme de texte s'il n'est pas en JSON.
async fn send(request: RequestBuilder) -> (u16, Value) {
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    let text = response.text().await.unwrap();
    let body = serde_json::from_str(&text).unwrap_or(Value::String(text));
    (status, body)
}

fn cookie(response: &Response) -> Option<String> {
    let cookies = response.headers().get_all("set-cookie").iter();
    let mut cookies = cookies.filter_map(|cookie| cookie.to_str().ok());
    // La langue et le fuseau sont lisibles par les écrans, la session jamais.
    let session = cookies.find(|cookie| cookie.contains("HttpOnly"))?;
    session.split(';').next().map(str::to_owned)
}

async fn browse(request: RequestBuilder) -> Page {
    let response = request.header("accept", "text/html").send().await.unwrap();
    let location = response.headers().get("location");
    let cookie = cookie(&response);
    Page {
        status: response.status().as_u16(),
        location: location.map_or("", |url| url.to_str().unwrap()).to_owned(),
        body: response.text().await.unwrap(),
        cookie,
    }
}
