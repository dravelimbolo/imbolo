//! Comptes et droits, valables quelle que soit l'architecture.

mod support;

use serde_json::json;
use support::App;

#[tokio::test]
async fn inscrit_connecte_et_deconnecte() {
    let mut app = App::start();
    let (email, password) = (App::unique_email(), "une phrase assez longue");
    app.register(&email, password).await;
    assert_eq!(app.get("/api/v1/auth/moi").await.0, 401);
    assert_eq!(app.login(&email, "mauvaise phrase").await, 401);
    assert_eq!(app.login(&email, password).await, 200);
    assert_eq!(app.get("/api/v1/auth/moi").await.0, 200);
    assert_eq!(app.get("/api/v1/auth/comptes").await.0, 403);
    assert_eq!(app.post("/api/v1/auth/deconnexion", json!({})).await.0, 204);
    assert_eq!(app.get("/api/v1/auth/moi").await.0, 401);
}

#[tokio::test]
async fn l_administrateur_gere_les_comptes() {
    let mut app = App::start();
    app.login_as_administrator().await;
    assert_eq!(app.get("/api/v1/auth/comptes").await.0, 200);
}
