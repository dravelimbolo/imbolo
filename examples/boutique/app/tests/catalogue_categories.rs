//! CRUD de Categorie, valable quelle que soit l'architecture.

mod support;

use serde_json::{Value, json};
use support::App;

const PATH: &str = "/api/v1/catalogue/categories";

/// Nombre différent à chaque appel : les tests partagent la même base.
fn unique() -> i64 {
    static CALLS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let start = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    i64::try_from((start + u128::from(call)) % 1_000_000_000_000).unwrap()
}

fn body() -> Value {
    json!({ "nom": format!("exemple-{:01}", unique()) })
}

#[tokio::test]
async fn cree_lit_modifie_et_supprime() {
    let mut app = App::start();
    app.login_as_administrator().await;
    let body = body();
    let mut expected = body.clone();
    let (status, created) = app.post(PATH, body.clone()).await;
    assert_eq!(status, 201, "{created}");
    let id = created["id"].as_i64().unwrap();
    expected["id"] = json!(id);
    assert_eq!(created, expected);

    let url = format!("{PATH}/{id}");
    assert_eq!(app.get(&url).await, (200, expected.clone()));
    assert_eq!(app.put(&url, body.clone()).await, (200, expected.clone()));
    let (status, list) = app.get(&format!("{PATH}?size=100")).await;
    assert_eq!(status, 200);
    assert!(list.as_array().unwrap().len() <= 100);

    assert_eq!(app.delete(&url).await.0, 204);
    assert_eq!(app.get(&url).await.0, 404);
    assert_eq!(app.put(&url, body).await.0, 404);
    assert_eq!(app.delete(&url).await.0, 404);
}

#[tokio::test]
async fn refuse_une_demande_incorrecte() {
    let mut app = App::start();
    app.login_as_administrator().await;
    let mut unknown = body();
    unknown["champ_inconnu"] = json!(1);
    assert_eq!(app.post(PATH, unknown).await.0, 422);
    assert_eq!(app.post(PATH, json!({})).await.0, 422);
    let mut empty = body();
    empty["nom"] = json!(" ");
    let (status, error) = app.post(PATH, empty).await;
    assert_eq!(
        (status, &error["fields"]["nom"]),
        (422, &json!("est obligatoire"))
    );
}

#[tokio::test]
async fn refuse_une_valeur_deja_prise() {
    let mut app = App::start();
    app.login_as_administrator().await;
    let first = body();
    assert_eq!(app.post(PATH, first.clone()).await.0, 201);
    let mut second = body();
    second["nom"] = first["nom"].clone();
    let (status, error) = app.post(PATH, second).await;
    let expected = json!("cette valeur existe déjà");
    assert_eq!((status, &error["fields"]["nom"]), (409, &expected));
}

#[tokio::test]
async fn cherche_trie_et_filtre() {
    let mut app = App::start();
    app.login_as_administrator().await;
    let body = body();
    let (_, created) = app.post(PATH, body.clone()).await;
    let search = body["nom"].as_str().unwrap().trim_start_matches(['+', '#']);
    let found = async |criteria: &str| {
        let (status, list) = app.get(&format!("{PATH}?sort=-id&{criteria}")).await;
        assert_eq!(status, 200, "{list}");
        let mut items = list.as_array().unwrap().iter();
        items.any(|item| item["id"] == created["id"])
    };
    // Un champ laissé vide par un formulaire ne réduit rien.
    assert!(found("page=&search=").await);
    assert!(found(&format!("size=100&search={search}")).await);
    assert!(!found("search=exem%25").await);
    for order in ["id", "-id", "nom", "-nom"] {
        assert_eq!(app.get(&format!("{PATH}?sort={order}")).await.0, 200);
    }
    let (status, error) = app.get(&format!("{PATH}?sort=inconnu")).await;
    assert_eq!(
        (status, &error["fields"]["sort"]),
        (422, &json!("ordre inconnu"))
    );
}

#[tokio::test]
async fn protege_les_donnees() {
    let mut app = App::start();
    // La boutique se visite sans compte.
    assert_eq!(app.get(PATH).await.0, 200);
    assert_eq!(app.post(PATH, json!({})).await.0, 401);

    app.login_as_member(&[]).await;
    assert_eq!(app.get(PATH).await.0, 200);
    let url = format!("{PATH}/{}", i64::MAX);
    assert_eq!(app.post(PATH, json!({})).await.0, 403);
    assert_eq!(app.put(&url, json!({})).await.0, 403);
    assert_eq!(app.delete(&url).await.0, 403);
    // Chaque droit s'accorde séparément.
    app.login_as_member(&["catalogue.categories.supprimer"])
        .await;
    assert_eq!(app.delete(&url).await.0, 404);
    assert_eq!(app.put(&url, json!({})).await.0, 403);
}
