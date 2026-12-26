//! Pages de Etiquette, dans un navigateur sans JavaScript.

mod support;

use serde_json::{Value, json};
use support::App;

const API: &str = "/api/v1/catalogue/etiquettes";
const PAGES: &str = "/catalogue/pages/etiquettes";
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

fn form() -> Vec<(&'static str, String)> {
    let body = body();
    vec![("nom", body["nom"].as_str().unwrap().to_owned())]
}

#[tokio::test]
async fn ajoute_modifie_puis_supprime() {
    let mut app = App::start();
    app.login_as_administrator().await;
    let fields = form();
    let fields: Vec<_> = fields
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    let fields = fields.as_slice();
    assert_eq!(app.page(PAGES).await.status, 200);
    assert_eq!(app.page(&format!("{PAGES}/ajout")).await.status, 200);
    let added = app.submit(PAGES, fields).await;
    let list = format!("{PAGES}?avis=cree");
    assert_eq!((added.status, added.location), (303, list.clone()));
    assert!(app.page(&list).await.body.contains("élément est créé."));

    let (_, element) = app.post(API, body()).await;
    let url = format!("{PAGES}/{}", element["id"]);
    assert_eq!(app.page(&url).await.status, 200);
    assert_eq!(app.page(&format!("{url}/fiche")).await.status, 200);
    let fields = form();
    let fields: Vec<_> = fields
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    let fields = fields.as_slice();
    assert_eq!(app.submit(&url, fields).await.status, 303);
    let removal = format!("{url}/suppression");
    assert_eq!(app.page(&removal).await.status, 200);
    assert_eq!(app.submit(&removal, &[]).await.status, 303);
    let absent = app.page(&url).await;
    assert_eq!(absent.status, 404);
    assert!(absent.body.contains("Page introuvable"));
}

#[tokio::test]
async fn reaffiche_une_saisie_refusee() {
    let mut app = App::start();
    app.login_as_administrator().await;
    let fields = form();
    let fields: Vec<_> = fields
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    let fields = fields.as_slice();
    let fields = fields.iter().map(|(name, value)| {
        let is_emptied = *name == "nom";
        (*name, if is_emptied { "" } else { *value })
    });
    let refused = app.submit(PAGES, &fields.collect::<Vec<_>>()).await;
    assert_eq!(refused.status, 422);
    assert!(
        refused.body.contains("id=\"nom-erreur\""),
        "{}",
        refused.body
    );
}

#[tokio::test]
async fn garde_la_recherche_dans_la_page() {
    let mut app = App::start();
    app.login_as_administrator().await;
    let list = app
        .page(&format!("{PAGES}?search=%22%3E%26+x&sort=-id"))
        .await;
    assert_eq!(list.status, 200);
    assert!(list.body.contains("Aucun résultat"));
    assert!(
        list.body.contains("value=\"&#34;&#62;&#38; x\""),
        "{}",
        list.body
    );
}

#[tokio::test]
async fn applique_les_droits_de_l_api() {
    let mut app = App::start();
    // La boutique se visite sans compte.
    let list = app.page(PAGES).await;
    assert_eq!(list.status, 200);
    assert!(list.body.contains(&format!("href=\"{PAGES}\"")));
    let refused = app.page(&format!("{PAGES}/ajout")).await;
    assert_eq!(refused.status, 303);
    assert!(refused.location.starts_with("/auth/pages/connexion?suite="));

    app.login_as_member(&[]).await;
    assert!(!app.page(PAGES).await.body.contains("Ajouter un élément"));
    assert_eq!(app.submit(PAGES, &[]).await.status, 403);
    app.login_as_member(&["catalogue.etiquettes.ajouter"]).await;
    assert_eq!(app.page(&format!("{PAGES}/ajout")).await.status, 200);
}
