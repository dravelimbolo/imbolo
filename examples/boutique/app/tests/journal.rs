//! Journal : une seule ligne par action réussie, quelle que soit la porte.

mod support;

use serde_json::{Value, json};
use support::App;

const API: &str = "/api/v1/catalogue";
const JOURNAL: &str = "/api/v1/auth/journal?size=100";
const SPACE: &str = "/administration/catalogue/etiquettes";
const PAGES: &str = "/catalogue/pages/etiquettes";

/// Nom différent à chaque appel : les tests partagent parfois la même base.
fn unique(name: &str) -> String {
    let start = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    format!("{name} {start}")
}

/// Actions notées pour un élément, de la plus ancienne à la plus récente.
async fn history(app: &App, resource: &str, id: &Value) -> Vec<String> {
    let path = format!("{JOURNAL}&resource=catalogue.{resource}&element={id}");
    let (status, entries) = app.get(&path).await;
    assert_eq!(status, 200, "{entries}");
    let entries = entries.as_array().unwrap().iter().rev();
    let shown = entries.map(|entry| {
        let text = |name: &str| entry[name].as_str().unwrap();
        let fields = entry["fields"].as_array().unwrap().iter();
        let fields: Vec<_> = fields.map(|name| name.as_str().unwrap()).collect();
        format!("{} {}", text("action"), fields.join(","))
            .trim()
            .to_owned()
    });
    shown.collect()
}

/// Identifiant d'une étiquette, trouvée par son nom.
async fn find(app: &App, name: &str) -> Value {
    let path = format!("{API}/etiquettes?search={}", name.replace(' ', "%20"));
    app.get(&path).await.1[0]["id"].clone()
}

#[tokio::test]
async fn l_api_note_l_auteur_et_les_champs() {
    let mut app = App::start();
    app.login_as_administrator().await;
    let name = unique("Bois");
    let created = app
        .post(&format!("{API}/etiquettes"), json!({ "nom": name }))
        .await;
    let id = &created.1["id"];
    let url = format!("{API}/etiquettes/{id}");
    let changed = json!({ "nom": unique("Chêne") });
    assert_eq!(app.put(&url, changed.clone()).await.0, 200);
    assert_eq!(app.put(&url, changed).await.0, 200);
    assert_eq!(app.put(&url, json!({ "nom": "" })).await.0, 422);

    app.login_as_member(&["catalogue.etiquettes.supprimer"])
        .await;
    let member = app.get("/api/v1/auth/moi").await.1["id"].clone();
    assert_eq!(app.put(&url, json!({ "nom": "Pin" })).await.0, 403);
    assert_eq!(app.delete(&url).await.0, 204);
    assert_eq!(app.delete(&url).await.0, 404);

    app.login_as_administrator().await;
    let expected = ["ajout", "modification nom", "suppression"];
    assert_eq!(history(&app, "etiquettes", id).await, expected);
    let path = format!("{JOURNAL}&resource=catalogue.etiquettes&element={id}");
    let entries = app.get(&path).await.1;
    let author = app.get(&format!("/api/v1/auth/comptes/{member}")).await.1;
    assert_eq!(entries[0]["email"], author["email"]);
    assert_ne!(entries[0]["email"], entries[1]["email"]);
}

#[tokio::test]
async fn les_pages_et_l_administration_ne_comptent_qu_une_fois() {
    let mut app = App::start();
    app.login_as_administrator().await;
    for (add, change, remove) in [
        (PAGES.to_owned(), "", "suppression"),
        (format!("{SPACE}/ajouter"), "", "supprimer"),
    ] {
        let (name, other) = (unique("Neuf"), unique("Ancien"));
        assert_eq!(app.submit(&add, &[("nom", &name)]).await.status, 303);
        let id = find(&app, &name).await;
        let item = format!("{}/{id}{change}", add.trim_end_matches("/ajouter"));
        let page = app.page(&item).await.body;
        let print = page.split_once("name=\"_empreinte\" value=\"");
        let print = print.map_or("", |(_, rest)| rest.split('"').next().unwrap());
        let fields = [("nom", other.as_str()), ("_empreinte", print)];
        // Les pages du site n'ont pas ce champ, et refusent un champ inconnu.
        let count = if print.is_empty() { 1 } else { 2 };
        let saved = app.submit(&item, &fields[..count]).await;
        assert_eq!(saved.status, 303, "{}", saved.body);
        assert_eq!(
            app.submit(&format!("{item}/{remove}"), &[]).await.status,
            303
        );
        let expected = ["ajout", "modification nom", "suppression"];
        assert_eq!(history(&app, "etiquettes", &id).await, expected, "{add}");
    }
}

#[tokio::test]
async fn un_fichier_et_une_suppression_groupee_sont_notes() {
    let mut app = App::start();
    app.login_as_administrator().await;
    let category = json!({ "nom": unique("Salon") });
    let category = app.post(&format!("{API}/categories"), category).await.1;
    let reference = unique("chaise").replace(' ', "-");
    let product = json!({
        "nom": "Chaise", "reference": reference, "description": null, "prix": "89.00", "stock": 8,
        "etat": "en_vente", "matiere": null, "couleur": null, "parution": null, "fabricant": null,
        "categorie_id": category["id"], "etiquettes_ids": [],
    });
    let (status, product) = app.post(&format!("{API}/produits"), product).await;
    assert_eq!(status, 201, "{product}");
    let id = &product["id"];
    let photo = format!("{API}/produits/{id}/fichiers/photo");
    let image = b"\x89PNG\r\n\x1a\n".to_vec();
    let sent = format!("{photo}?name=chaise.png");
    let (status, answer) = app
        .upload("PUT", &sent, "application/octet-stream", image)
        .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(app.delete(&photo).await.0, 204);

    let space = "/administration/catalogue/produits/suppression-groupee";
    let fields = [("id", id.to_string())];
    let fields = fields
        .each_ref()
        .map(|(name, value)| (*name, value.as_str()));
    assert_eq!(app.submit(space, &fields).await.status, 303);
    let expected = [
        "ajout",
        "modification photo",
        "modification photo",
        "suppression",
    ];
    assert_eq!(history(&app, "produits", id).await, expected);
}
