//! Commandes reçues, dans un navigateur sans JavaScript.

mod support;

use support::App;

const PAGES: &str = "/commandes/pages/commandes";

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
    let refused = app.page(PAGES).await;
    assert_eq!(refused.status, 303);
    assert!(refused.location.starts_with("/auth/pages/connexion?suite="));

    let link = format!("href=\"{PAGES}\"");
    app.login_as_member(&[]).await;
    assert_eq!(app.page(PAGES).await.status, 403);
    assert!(
        !app.page("/catalogue/pages/produits")
            .await
            .body
            .contains(&link)
    );

    app.login_as_member(&["commandes.commandes.voir"]).await;
    let list = app.page(PAGES).await;
    assert_eq!(list.status, 200);
    assert!(list.body.contains(&link));
    assert!(!list.body.contains("Ajouter un élément"));
    assert_eq!(app.submit(PAGES, &[]).await.status, 405);
}
