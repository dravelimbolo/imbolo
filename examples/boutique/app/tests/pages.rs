//! Pages communes à toute l'application.

mod support;

use support::App;

#[tokio::test]
async fn affiche_l_accueil_et_ses_styles() {
    let app = App::start();
    assert_eq!(app.page("/").await.location, "/catalogue/pages/produits");
    let accueil = app.page("/catalogue/pages/produits").await;
    assert_eq!(accueil.status, 200);
    assert!(accueil.body.contains("Objets pour la maison"));
    for file in ["/styles.css", "/icone.svg", "/icone-nuit.svg"] {
        assert!(accueil.body.contains(file), "{file}");
        assert_eq!(app.page(file).await.status, 200, "{file}");
    }
}

#[tokio::test]
async fn presente_les_erreurs_dans_une_page() {
    let app = App::start();
    let absent = app.page("/adresse-absente").await;
    assert_eq!(absent.status, 404);
    assert!(absent.body.contains("Page introuvable"));
    // Un client de l'API ne reçoit pas de page.
    let (status, body) = app.get("/adresse-absente").await;
    assert_eq!(status, 404);
    assert!(!body.to_string().contains("<html"));
}
