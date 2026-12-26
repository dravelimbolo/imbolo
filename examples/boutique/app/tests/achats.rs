//! Achats : le stock et les commandes restent toujours d'accord.

mod support;

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{Value, json};
use support::{App, Page};

const PRODUCTS: &str = "/api/v1/catalogue/produits";
const PURCHASES: &str = "/api/v1/commandes/achats";
const PAGES: &str = "/commandes/pages/achats";
const MISSING: i64 = 999_999_999;

/// Texte différent à chaque appel : les tests peuvent partager la même base.
fn unique() -> String {
    static CALLS: AtomicU32 = AtomicU32::new(0);
    let start = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    format!("essai-{start}-{}", CALLS.fetch_add(1, Ordering::Relaxed))
}

async fn start() -> App {
    let mut app = App::start();
    app.login_as_administrator().await;
    app
}

async fn product(app: &App, stock: i64, state: &str) -> i64 {
    let category = json!({ "nom": unique() });
    let (_, category) = app.post("/api/v1/catalogue/categories", category).await;
    let body = json!({
        "nom": "Lampe", "reference": unique(), "prix": "15.00", "stock": stock, "etat": state,
        "categorie_id": category["id"], "etiquettes_ids": []
    });
    let (status, product) = app.post(PRODUCTS, body).await;
    assert_eq!(status, 201, "{product}");
    product["id"].as_i64().unwrap()
}

async fn stock(app: &App, id: i64) -> i64 {
    let (_, product) = app.get(&format!("{PRODUCTS}/{id}")).await;
    product["stock"].as_i64().unwrap()
}

async fn order(app: &App, reference: &str, product: i64, quantity: i64) -> (u16, Value) {
    let body = json!({ "reference": reference, "produit": product, "quantite": quantity });
    app.post(PURCHASES, body).await
}

fn sheet(product: i64) -> String {
    format!("/catalogue/pages/produits/{product}/fiche")
}

/// Identifiant du formulaire affiché sur une fiche.
fn request(page: &Page) -> String {
    let (_, rest) = page.body.split_once(r#"name="demande" value=""#).unwrap();
    rest.split_once('"').unwrap().0.to_owned()
}

/// Envoie le formulaire d'une fiche.
async fn buy(app: &mut App, request: &str, product: i64, quantity: i64) -> Page {
    let (product, quantity) = (product.to_string(), quantity.to_string());
    let fields = [
        ("produit", product.as_str()),
        ("quantite", quantity.as_str()),
        ("demande", request),
    ];
    app.submit(PAGES, &fields).await
}

#[tokio::test]
async fn passe_puis_retrouve_une_commande() {
    let app = start().await;
    let (product, reference) = (product(&app, 5, "en_vente").await, unique());
    let (status, order) = order(&app, &reference, product, 2).await;
    assert_eq!(status, 201, "{order}");
    let read = [&order["article"], &order["quantite"], &order["total"]];
    assert_eq!(read, [&json!("Lampe"), &json!(2), &json!("30.00")]);
    let found = app.get(&format!("{PURCHASES}/{reference}")).await;
    assert_eq!(found, (200, order));
    assert_eq!(stock(&app, product).await, 3);
}

#[tokio::test]
async fn refuse_sans_rien_changer() {
    let app = start().await;
    let few = product(&app, 1, "en_vente").await;
    let paused = product(&app, 5, "en_pause").await;
    let reference = unique();
    let (status, error) = order(&app, &reference, few, 2).await;
    assert_eq!((status, &error["kind"]), (409, &json!("conflict")));
    assert_eq!(app.get(&format!("{PURCHASES}/{reference}")).await.0, 404);
    assert_eq!(order(&app, &unique(), paused, 1).await.0, 409);
    assert_eq!(order(&app, &unique(), MISSING, 1).await.0, 404);
    assert_eq!(order(&app, &unique(), few, 0).await.0, 422);
    assert_eq!(order(&app, &unique(), few, i64::MAX).await.0, 422);
    assert_eq!(order(&app, " ", few, 1).await.0, 422);
    assert_eq!((stock(&app, few).await, stock(&app, paused).await), (1, 5));
}

#[tokio::test]
async fn rend_le_stock_si_l_enregistrement_echoue() {
    let app = start().await;
    let (product, reference) = (product(&app, 5, "en_vente").await, unique());
    assert_eq!(order(&app, &reference, product, 1).await.0, 201);
    assert_eq!(order(&app, &reference, product, 3).await.0, 409);
    assert_eq!(stock(&app, product).await, 4);
}

#[tokio::test]
async fn ne_vend_jamais_plus_que_le_stock() {
    let app = Arc::new(start().await);
    let product = product(&app, 5, "en_vente").await;
    let orders = (0..12).map(|_| {
        let app = Arc::clone(&app);
        tokio::spawn(async move { order(&app, &unique(), product, 1).await.0 })
    });
    let mut accepted = 0;
    for order in orders.collect::<Vec<_>>() {
        match order.await.unwrap() {
            201 => accepted += 1,
            status => assert_eq!(status, 409),
        }
    }
    assert_eq!((accepted, stock(&app, product).await), (5, 0));
}

/// Le même visiteur, sans compte, face à la boutique que l'administrateur a remplie.
async fn visit(stock: i64, state: &str) -> (App, i64) {
    let mut app = start().await;
    let product = product(&app, stock, state).await;
    app.sign_out();
    (app, product)
}

#[tokio::test]
async fn achete_depuis_la_fiche_sans_compte() {
    let (mut app, product) = visit(4, "en_vente").await;
    assert_eq!(app.page("/").await.location, "/catalogue/pages/produits");
    let page = app.page(&sheet(product)).await;
    assert_eq!(page.status, 200);
    assert!(page.body.contains("60,00\u{a0}€"), "{}", page.body);
    assert!(!page.body.contains("Modifier"));
    let request = request(&page);
    let bought = buy(&mut app, &request, product, 3).await;
    assert_eq!(bought.status, 303, "{}", bought.body);
    assert!(bought.location.starts_with(&format!("{PAGES}/BT-")));
    let receipt = app.page(&bought.location).await;
    assert_eq!(receipt.status, 200);
    assert!(receipt.body.contains("Commande confirmée"));
    assert!(receipt.body.contains("45,00\u{a0}€"), "{}", receipt.body);

    // Un second envoi rend le même reçu, sans commander une deuxième fois.
    let again = buy(&mut app, &request, product, 3).await;
    assert_eq!(again.location, bought.location);
    assert_eq!(stock(&app, product).await, 1);
}

#[tokio::test]
async fn explique_un_stock_change_depuis_l_affichage() {
    let (mut app, product) = visit(5, "en_vente").await;
    let request = request(&app.page(&sheet(product)).await);
    assert_eq!(order(&app, &unique(), product, 3).await.0, 201);
    let refused = buy(&mut app, &request, product, 5).await;
    assert_eq!(refused.status, 409);
    assert!(refused.body.contains("Stock insuffisant"));
    assert!(refused.body.contains("il en reste 2."), "{}", refused.body);
    assert_eq!(stock(&app, product).await, 2);
}

#[tokio::test]
async fn montre_le_total_avant_de_commander_un_grand_nombre() {
    let (mut app, product) = visit(200, "en_vente").await;
    let request = request(&app.page(&sheet(product)).await);
    let id = product.to_string();
    let fields = |shown| {
        let (product, demande) = (id.as_str(), request.as_str());
        [
            ("produit", product),
            ("quantite", "100"),
            ("demande", demande),
            ("total_pour", shown),
        ]
    };
    let unseen = app.submit(PAGES, &fields("1")).await;
    assert_eq!(unseen.location, format!("{}?quantite=100", sheet(product)));
    let page = app.page(&unseen.location).await.body;
    assert!(
        page.contains("Total pour 100") && page.contains("500,00\u{a0}€"),
        "{page}"
    );
    assert_eq!(stock(&app, product).await, 200);
    let bought = app.submit(PAGES, &fields("100")).await;
    assert!(bought.location.starts_with(&format!("{PAGES}/BT-")));
    assert_eq!(stock(&app, product).await, 100);
}

#[tokio::test]
async fn ne_propose_pas_un_objet_indisponible() {
    for (stock, state, reason) in [(0, "en_vente", "Épuisé"), (4, "en_pause", "Vente en pause")] {
        let (app, product) = visit(stock, state).await;
        let page = app.page(&sheet(product)).await.body;
        assert!(
            page.contains(reason) && !page.contains("name=\"demande\""),
            "{page}"
        );
    }
}

#[tokio::test]
async fn garde_les_commandes_pour_le_personnel() {
    let mut app = start().await;
    let product = product(&app, 5, "en_vente").await;
    let (_, order) = order(&app, &unique(), product, 1).await;
    let list = "/administration/commandes/commandes";
    let page = app.page(list).await;
    assert_eq!(page.status, 200);
    assert!(
        !page.body.contains(&format!("{list}/ajouter")),
        "{}",
        page.body
    );
    // Ni création, ni modification, ni suppression : elles ne toucheraient pas au stock.
    let api = "/api/v1/commandes/commandes";
    let one = format!("{api}/{}", order["id"]);
    assert_eq!(app.get(&one).await.0, 200);
    assert_eq!(app.post(api, json!({})).await.0, 405);
    assert_eq!(app.put(&one, json!({})).await.0, 405);
    assert_eq!(app.delete(&one).await.0, 405);
    app.sign_out();
    assert_eq!(app.get(api).await.0, 401);
}
