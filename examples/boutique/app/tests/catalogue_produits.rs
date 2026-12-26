//! CRUD de Produit, valable quelle que soit l'architecture.

mod support;

use serde_json::{Value, json};
use support::App;

const PATH: &str = "/api/v1/catalogue/produits";

/// Nombre différent à chaque appel : les tests partagent la même base.
fn unique() -> i64 {
    static CALLS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let start = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    i64::try_from((start + u128::from(call)) % 1_000_000_000_000).unwrap()
}

/// Crée d'abord les éléments liés.
async fn body(app: &App) -> Value {
    let categorie_id = created(
        app,
        "/api/v1/catalogue/categories",
        json!({ "nom": format!("exemple-{:01}", unique()) }),
    )
    .await;
    let etiquettes_ids = created(
        app,
        "/api/v1/catalogue/etiquettes",
        json!({ "nom": format!("exemple-{:01}", unique()) }),
    )
    .await;
    json!({ "nom": "Exemple", "reference": format!("exemple-{:01}", unique()), "description": "Exemple", "prix": "42.50", "stock": 42, "etat": "en_vente", "matiere": "Exemple", "couleur": "#0f5c4a", "parution": "2026-07-14", "fabricant": "https://example.org/exemple", "categorie_id": categorie_id, "etiquettes_ids": [etiquettes_ids] })
}

async fn created(app: &App, path: &str, body: Value) -> Value {
    let (status, created) = app.post(path, body).await;
    assert_eq!(status, 201, "{created}");
    created["id"].clone()
}

#[tokio::test]
async fn cree_lit_modifie_et_supprime() {
    let mut app = App::start();
    app.login_as_administrator().await;
    let body = body(&app).await;
    let mut expected = body.clone();
    let (status, created) = app.post(PATH, body.clone()).await;
    assert_eq!(status, 201, "{created}");
    let id = created["id"].as_i64().unwrap();
    expected["id"] = json!(id);
    let linked = format!("/api/v1/catalogue/categories/{}", body["categorie_id"]);
    expected["categorie"] = app.get(&linked).await.1["nom"].clone();
    expected["etiquettes"] = json!([null]);
    let linked = format!("/api/v1/catalogue/etiquettes/{}", body["etiquettes_ids"][0]);
    expected["etiquettes"][0] = app.get(&linked).await.1["nom"].clone();
    expected["photo"] = json!(null);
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
    let mut unknown = body(&app).await;
    unknown["champ_inconnu"] = json!(1);
    assert_eq!(app.post(PATH, unknown).await.0, 422);
    assert_eq!(app.post(PATH, json!({})).await.0, 422);
    let mut empty = body(&app).await;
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
    let first = body(&app).await;
    assert_eq!(app.post(PATH, first.clone()).await.0, 201);
    let mut second = body(&app).await;
    second["reference"] = first["reference"].clone();
    let (status, error) = app.post(PATH, second).await;
    let expected = json!("cette valeur existe déjà");
    assert_eq!((status, &error["fields"]["reference"]), (409, &expected));
}

#[tokio::test]
async fn cherche_trie_et_filtre() {
    let mut app = App::start();
    app.login_as_administrator().await;
    let body = body(&app).await;
    let (_, created) = app.post(PATH, body.clone()).await;
    let categorie_id = &body["categorie_id"];
    let etiquettes_ids = &body["etiquettes_ids"][0];
    let found = async |criteria: &str| {
        let (status, list) = app.get(&format!("{PATH}?sort=-id&{criteria}")).await;
        assert_eq!(status, 200, "{list}");
        let mut items = list.as_array().unwrap().iter();
        items.any(|item| item["id"] == created["id"])
    };
    // Un champ laissé vide par un formulaire ne réduit rien.
    assert!(found("page=&search=&etat=&categorie_id=&etiquettes_ids=").await);
    assert!(found(&format!("size=100&search=eXEMPLE&etat=en_vente&categorie_id={categorie_id}&etiquettes_ids={etiquettes_ids}")).await);
    assert!(!found("search=exem%25").await);
    assert!(!found("etat=inconnu").await);
    assert!(!found("categorie_id=0").await);
    assert!(!found("etiquettes_ids=0").await);
    for order in [
        "id",
        "-id",
        "nom",
        "-nom",
        "reference",
        "-reference",
        "prix",
        "-prix",
        "stock",
        "-stock",
        "etat",
        "-etat",
        "matiere",
        "-matiere",
        "couleur",
        "-couleur",
        "parution",
        "-parution",
        "fabricant",
        "-fabricant",
    ] {
        assert_eq!(app.get(&format!("{PATH}?sort={order}")).await.0, 200);
    }
    let (status, error) = app.get(&format!("{PATH}?sort=inconnu")).await;
    assert_eq!(
        (status, &error["fields"]["sort"]),
        (422, &json!("ordre inconnu"))
    );
}

#[tokio::test]
async fn protege_les_elements_lies() {
    let mut app = App::start();
    app.login_as_administrator().await;
    let body = body(&app).await;
    let mut unknown = body.clone();
    unknown["categorie_id"] = json!(i64::MAX);
    let (status, error) = app.post(PATH, unknown).await;
    let expected = json!("cet élément n'existe pas");
    assert_eq!((status, &error["fields"]["categorie_id"]), (422, &expected));

    let id = created(&app, PATH, body.clone()).await;
    let linked = format!("/api/v1/catalogue/categories/{}", body["categorie_id"]);
    assert_eq!(app.delete(&linked).await.0, 409);
    let choices = format!("{PATH}/choix/categorie_id?current={}", body["categorie_id"]);
    let (status, choices) = app.get(&choices).await;
    assert_eq!(status, 200);
    let mut choices = choices.as_array().unwrap().iter();
    assert!(choices.any(|choice| choice["id"] == body["categorie_id"]));

    assert_eq!(app.delete(&format!("{PATH}/{id}")).await.0, 204);
    assert_eq!(app.delete(&linked).await.0, 204);
}

#[tokio::test]
async fn remplace_les_elements_lies() {
    let mut app = App::start();
    app.login_as_administrator().await;
    let mut body = body(&app).await;
    let linked = body["etiquettes_ids"][0].clone();
    let mut unknown = body.clone();
    unknown["etiquettes_ids"] = json!([linked, i64::MAX]);
    let (status, error) = app.post(PATH, unknown).await;
    let expected = json!("cet élément n'existe pas");
    assert_eq!(
        (status, &error["fields"]["etiquettes_ids"]),
        (422, &expected)
    );

    // Un identifiant répété compte une fois.
    body["etiquettes_ids"] = json!([linked, linked]);
    let id = created(&app, PATH, body.clone()).await;
    let item = format!("{PATH}/{id}");
    let (_, saved) = app.get(&item).await;
    assert_eq!(saved["etiquettes_ids"], json!([linked]));
    assert_eq!(saved["etiquettes"].as_array().unwrap().len(), 1);
    let target = format!("/api/v1/catalogue/etiquettes/{linked}");
    assert_eq!(app.delete(&target).await.0, 409);
    let (status, choices) = app
        .get(&format!("{PATH}/choix/etiquettes_ids?current={linked}"))
        .await;
    assert_eq!(status, 200);
    let mut choices = choices.as_array().unwrap().iter();
    assert!(choices.any(|choice| choice["id"] == linked));

    body["etiquettes_ids"] = json!([]);
    let (status, saved) = app.put(&item, body).await;
    assert_eq!((status, &saved["etiquettes"]), (200, &json!([])));
    assert_eq!(app.delete(&target).await.0, 204);
    assert_eq!(app.delete(&item).await.0, 204);
}

const BINARY: &str = "application/octet-stream";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nimage";

#[tokio::test]
async fn joint_un_fichier() {
    let mut app = App::start();
    app.login_as_administrator().await;
    let body = body(&app).await;
    let (_, created) = app.post(PATH, body.clone()).await;
    let url = format!("{PATH}/{}", created["id"]);
    let file = format!("{url}/fichiers/photo");
    assert_eq!(app.get(&file).await.0, 404);
    // Plus grand que la limite des autres demandes.
    let large = vec![7; 3 * 1024 * 1024];
    let (status, sent) = app.upload("PUT", &file, BINARY, large).await;
    assert_eq!((status, &sent["size"]), (200, &json!(3 * 1024 * 1024)));
    assert_eq!(app.header(&file, "content-type").await, BINARY);

    let named = format!("{file}?name=essai.png");
    let (_, sent) = app.upload("PUT", &named, BINARY, PNG.to_vec()).await;
    assert_eq!(
        sent,
        json!({ "name": "essai.png", "media_type": "image/png", "size": PNG.len() })
    );
    assert_eq!(app.header(&file, "content-type").await, "image/png");

    app.login_as_member(&[]).await;
    assert_eq!(app.get(&file).await.0, 200);
    assert_eq!(app.upload("PUT", &file, BINARY, PNG.to_vec()).await.0, 403);
    assert_eq!(app.delete(&file).await.0, 403);
    app.login_as_administrator().await;

    // Modifier l'élément garde le fichier, le supprimer l'emporte.
    let (status, updated) = app.put(&url, body).await;
    assert_eq!((status, &updated["photo"]), (200, &sent));
    assert_eq!(app.get(&url).await.1["photo"], sent);
    let (_, list) = app.get(&format!("{PATH}?sort=-id")).await;
    let listed = list
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == created["id"]);
    assert_eq!(listed.unwrap()["photo"], sent);
    assert_eq!(app.delete(&url).await.0, 204);
    assert_eq!(app.get(&file).await.0, 404);
}

#[tokio::test]
async fn protege_les_donnees() {
    let mut app = App::start();
    // La boutique se visite sans compte.
    assert_eq!(app.get(PATH).await.0, 200);
    assert_eq!(app.post(PATH, json!({})).await.0, 401);

    app.login_as_member(&[]).await;
    assert_eq!(app.get(PATH).await.0, 200);
    // Les choix servent aussi à filtrer la liste.
    assert_eq!(app.get(&format!("{PATH}/choix/categorie_id")).await.0, 200);
    let url = format!("{PATH}/{}", i64::MAX);
    assert_eq!(app.post(PATH, json!({})).await.0, 403);
    assert_eq!(app.put(&url, json!({})).await.0, 403);
    assert_eq!(app.delete(&url).await.0, 403);
    // Chaque droit s'accorde séparément.
    app.login_as_member(&["catalogue.produits.supprimer"]).await;
    assert_eq!(app.delete(&url).await.0, 404);
    assert_eq!(app.put(&url, json!({})).await.0, 403);
}
