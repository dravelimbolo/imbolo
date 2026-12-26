//! Comportement public, identique quelle que soit l'architecture.
//!
//! `BASE_URL` vise une application déjà lancée. Sans elle, chaque test démarre
//! la sienne.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use reqwest::Client;
use serde_json::{Value, json};

struct App {
    url: String,
    client: Client,
    process: Option<Child>,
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
    fn start() -> Self {
        let client = Client::new();
        if let Ok(url) = std::env::var("BASE_URL") {
            return Self {
                url,
                client,
                process: None,
            };
        }
        let mut process = Command::new(env!("CARGO_BIN_EXE_boutique"))
            .env("FW_ADDRESS", "127.0.0.1:0")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(process.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let url = line.trim().trim_start_matches("écoute sur ").to_owned();
        Self {
            url,
            client,
            process: Some(process),
        }
    }

    async fn post(&self, path: &str, body: Value) -> (u16, Value) {
        let url = format!("{}{path}", self.url);
        let response = self.client.post(url).json(&body).send().await.unwrap();
        (response.status().as_u16(), response.json().await.unwrap())
    }

    async fn get(&self, path: &str) -> (u16, Value) {
        let response = self
            .client
            .get(format!("{}{path}", self.url))
            .send()
            .await
            .unwrap();
        (response.status().as_u16(), response.json().await.unwrap())
    }

    async fn product(&self, stock: u32) -> u64 {
        let body = json!({ "name": "Lampe", "price_cents": 1500, "stock": stock });
        let (status, product) = self.post("/api/v1/catalogue/produits", body).await;
        assert_eq!(status, 201);
        product["id"].as_u64().unwrap()
    }

    async fn stock(&self, id: u64) -> u64 {
        self.get(&format!("/api/v1/catalogue/produits/{id}"))
            .await
            .1["stock"]
            .as_u64()
            .unwrap()
    }

    /// Page affichée à une personne, redirections suivies : code, adresse et contenu.
    async fn page(&self, path: &str) -> (u16, String, String) {
        let request = self.client.get(format!("{}{path}", self.url));
        Self::show(request).await
    }

    /// Envoie le formulaire d'une fiche.
    async fn buy(&self, demande: &str, product: u64, quantity: u32) -> (u16, String, String) {
        let body = format!("produit={product}&quantite={quantity}&demande={demande}");
        let request = self
            .client
            .post(format!("{}/commandes/pages", self.url))
            .header("content-type", "application/x-www-form-urlencoded")
            .header("origin", &self.url)
            .body(body);
        Self::show(request).await
    }

    async fn show(request: reqwest::RequestBuilder) -> (u16, String, String) {
        let response = request.header("accept", "text/html").send().await.unwrap();
        let (status, path) = (response.status().as_u16(), response.url().path().to_owned());
        (status, path, response.text().await.unwrap())
    }

    async fn order(&self, reference: &str, product: u64, quantity: u32) -> (u16, Value) {
        let body = json!({ "reference": reference, "product_id": product, "quantity": quantity });
        self.post("/api/v1/commandes", body).await
    }
}

/// Référence unique, même si plusieurs séries visent la même application.
fn reference() -> String {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("ref-{now}-{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

/// Identifiant du formulaire affiché sur une fiche.
fn demande(page: &str) -> String {
    let (_, rest) = page.split_once(r#"name="demande" value=""#).unwrap();
    rest.split_once('"').unwrap().0.to_owned()
}

#[tokio::test]
async fn passe_puis_retrouve_une_commande() {
    let app = App::start();
    let (product, reference) = (app.product(5).await, reference());
    let expected = json!({
        "reference": reference, "product_id": product, "quantity": 2, "total_cents": 3000
    });
    assert_eq!(
        app.order(&reference, product, 2).await,
        (201, expected.clone())
    );
    assert_eq!(
        app.get(&format!("/api/v1/commandes/{reference}")).await,
        (200, expected)
    );
    assert_eq!(app.stock(product).await, 3);
}

#[tokio::test]
async fn refuse_un_stock_insuffisant_sans_rien_changer() {
    let app = App::start();
    let (product, reference) = (app.product(1).await, reference());
    let (status, error) = app.order(&reference, product, 2).await;
    assert_eq!((status, &error["kind"]), (409, &json!("conflict")));
    assert_eq!(app.stock(product).await, 1);
    assert_eq!(
        app.get(&format!("/api/v1/commandes/{reference}")).await.0,
        404
    );
}

#[tokio::test]
async fn rend_le_stock_si_l_enregistrement_echoue() {
    let app = App::start();
    let (product, reference) = (app.product(5).await, reference());
    assert_eq!(app.order(&reference, product, 1).await.0, 201);
    assert_eq!(app.order(&reference, product, 3).await.0, 409);
    assert_eq!(app.stock(product).await, 4);
}

#[tokio::test]
async fn distingue_les_demandes_incorrectes() {
    let app = App::start();
    let product = app.product(5).await;
    assert_eq!(app.order(&reference(), 999_999_999, 1).await.0, 404);
    assert_eq!(app.order(&reference(), product, 0).await.0, 422);
    assert_eq!(app.order(" ", product, 1).await.0, 422);
    assert_eq!(app.stock(product).await, 5);
}

#[tokio::test]
async fn ne_vend_jamais_plus_que_le_stock() {
    let app = std::sync::Arc::new(App::start());
    let product = app.product(5).await;
    let orders: Vec<_> = (0..12)
        .map(|_| {
            let app = std::sync::Arc::clone(&app);
            tokio::spawn(async move { app.order(&reference(), product, 1).await.0 })
        })
        .collect();
    let mut accepted = 0;
    for order in orders {
        match order.await.unwrap() {
            201 => accepted += 1,
            status => assert_eq!(status, 409),
        }
    }
    assert_eq!(accepted, 5);
    assert_eq!(app.stock(product).await, 0);
}

#[tokio::test]
async fn commande_depuis_la_fiche_puis_affiche_un_recu() {
    let app = App::start();
    let product = app.product(4).await;
    let (status, path, list) = app.page("/").await;
    assert_eq!((status, path.as_str()), (200, "/catalogue/pages/produits"));
    let sheet = format!("/catalogue/pages/produits/{product}");
    assert!(list.contains(&sheet));

    let (status, _, page) = app.page(&sheet).await;
    assert_eq!(status, 200);
    assert!(page.contains("60,00&nbsp;€"));
    let demande = demande(&page);
    let (status, receipt, page) = app.buy(&demande, product, 3).await;
    assert_eq!(status, 200);
    assert!(receipt.starts_with("/commandes/pages/BT-"));
    assert!(page.contains("Commande confirmée") && page.contains("45,00&nbsp;€"));

    // Ni un second envoi ni un rechargement ne commandent une deuxième fois.
    assert_eq!(app.buy(&demande, product, 3).await.1, receipt);
    assert_eq!(app.page(&receipt).await.0, 200);
    assert_eq!(app.stock(product).await, 1);
}

#[tokio::test]
async fn explique_un_stock_change_depuis_l_affichage() {
    let app = App::start();
    let product = app.product(5).await;
    let sheet = format!("/catalogue/pages/produits/{product}");
    let demande = demande(&app.page(&sheet).await.2);
    assert_eq!(app.order(&reference(), product, 3).await.0, 201);

    let (status, _, page) = app.buy(&demande, product, 5).await;
    assert_eq!(status, 409);
    assert!(page.contains("Stock insuffisant") && page.contains("Il en reste 2 en stock."));
    assert_eq!(app.stock(product).await, 2);
}

#[tokio::test]
async fn montre_le_total_avant_de_commander_un_grand_nombre() {
    let app = App::start();
    let product = app.product(200).await;
    let sheet = format!("/catalogue/pages/produits/{product}");
    let demande = demande(&app.page(&sheet).await.2);
    let stale = format!("{demande}&total_pour=1");
    let (status, path, page) = app.buy(&stale, product, 100).await;
    assert_eq!((status, path), (200, sheet));
    assert!(page.contains("Total pour 100") && page.contains("1&nbsp;500,00&nbsp;€"));
    assert_eq!(app.stock(product).await, 200);

    let shown = format!("{demande}&total_pour=100");
    let (_, path, _) = app.buy(&shown, product, 100).await;
    assert!(path.starts_with("/commandes/pages/BT-"));
    assert_eq!(app.stock(product).await, 100);
}

#[tokio::test]
async fn presente_les_refus_dans_une_page() {
    let app = App::start();
    let (status, _, page) = app.page("/catalogue/pages/produits/999999999").await;
    assert_eq!(status, 404);
    assert!(page.contains("Produit introuvable"));
    let empty = app.product(0).await;
    let (_, _, page) = app
        .page(&format!("/catalogue/pages/produits/{empty}"))
        .await;
    assert!(page.contains("Épuisé") && !page.contains("<form"));
}
