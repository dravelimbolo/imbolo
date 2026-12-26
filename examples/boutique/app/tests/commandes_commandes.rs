//! Lecture des commandes par le personnel, valable quelle que soit l'architecture.

mod support;

use serde_json::json;
use support::App;

const PATH: &str = "/api/v1/commandes/commandes";

#[tokio::test]
async fn trie_et_refuse_un_ordre_inconnu() {
    let mut app = App::start();
    app.login_as_administrator().await;
    for field in [
        "id",
        "reference",
        "produit",
        "article",
        "quantite",
        "total",
        "passee_le",
    ] {
        for order in [field.to_owned(), format!("-{field}")] {
            assert_eq!(app.get(&format!("{PATH}?sort={order}")).await.0, 200);
        }
    }
    let (status, error) = app.get(&format!("{PATH}?sort=inconnu")).await;
    let found = (status, &error["fields"]["sort"]);
    assert_eq!(found, (422, &json!("ordre inconnu")));
}

#[tokio::test]
async fn protege_les_donnees() {
    let mut app = App::start();
    assert_eq!(app.get(PATH).await.0, 401);
    app.login_as_member(&[]).await;
    assert_eq!(app.get(PATH).await.0, 403);
    app.login_as_member(&["commandes.commandes.voir"]).await;
    assert_eq!(app.get(PATH).await.0, 200);
    assert_eq!(app.get(&format!("{PATH}/{}", i64::MAX)).await.0, 404);
}
