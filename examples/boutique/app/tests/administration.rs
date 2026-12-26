//! Espace d'administration : ouvert avec son droit, fermé aux autres comptes.

mod support;

use support::App;

const SPACE: &str = "/administration";
const PASSWORD: &str = "une phrase assez longue";

#[tokio::test]
async fn s_ouvre_a_l_administrateur() {
    let mut app = App::start();
    app.login_as_administrator().await;
    let page = app.page(SPACE).await;
    assert_eq!(page.status, 200);
    assert!(page.body.contains("action=\"/administration/deconnexion\""));
    let style = app
        .page("/administration/fichiers/administration.css")
        .await;
    assert_eq!(style.status, 200);
}

#[tokio::test]
async fn reste_ferme_sans_le_droit_d_ouvrir() {
    let mut app = App::start();
    app.login_as_member(&[]).await;
    assert_eq!(app.page(SPACE).await.status, 403);
}

#[tokio::test]
async fn ce_droit_seul_ne_montre_aucune_ressource() {
    let mut app = App::start();
    app.login_as_member(&["administration.ouvrir"]).await;
    let page = app.page(SPACE).await;
    assert_eq!(page.status, 200);
    assert!(!page.body.contains("/administration/auth/comptes\""));
}

#[tokio::test]
async fn l_administrateur_cree_un_compte() {
    let mut app = App::start();
    let list = "/administration/auth/comptes";
    let new = "/administration/auth/comptes/ajouter";
    let email = App::unique_email();
    let fields = [("email", email.as_str()), ("password", PASSWORD)];
    app.register(&App::unique_email(), PASSWORD).await;
    assert_eq!(app.page(list).await.status, 303);
    app.login_as_administrator().await;
    let refused = app
        .submit(new, &[("email", "ada"), ("password", PASSWORD)])
        .await;
    assert_eq!(refused.status, 422);
    assert!(refused.body.contains("value=\"ada\""));
    assert_eq!(app.submit(new, &fields).await.status, 303);
    // Une application déjà lancée garde les comptes des essais précédents : la recherche le trouve.
    let found = app.page(&format!("{list}?search={email}")).await;
    assert!(found.body.contains(&email), "{}", found.body);

    // Une personne sans ce rôle ne voit ni la liste ni le lien.
    assert_eq!(app.login(&email, PASSWORD).await, 200);
    assert_eq!(app.page(list).await.status, 403);
    assert_eq!(app.submit(new, &fields).await.status, 403);
    assert!(!app.page("/").await.body.contains(list));
}

#[tokio::test]
async fn gere_les_groupes_et_les_droits() {
    let mut app = App::start();
    let (list, new) = (
        "/administration/auth/groupes",
        "/administration/auth/groupes/ajouter",
    );
    app.login_as_member(&[]).await;
    for path in [list, new, "/administration/auth/comptes/1"] {
        assert_eq!(app.page(path).await.status, 403, "{path}");
    }
    let email = App::unique_email();
    app.register(&email, PASSWORD).await;
    app.login_as_administrator().await;
    assert_eq!(
        app.page("/administration/fichiers/administration.css")
            .await
            .status,
        200
    );

    let refused = app.submit(new, &[("name", "Vendeurs du sud")]).await;
    assert_eq!(refused.status, 422);
    assert!(refused.body.contains("value=\"Vendeurs du sud\""));
    // Une application déjà lancée garde les groupes des essais précédents.
    let name = format!("g{}", &email[..20]);
    assert_eq!(app.submit(new, &[("name", &name)]).await.status, 303);
    let edit = format!("/administration/auth/groupes/{name}");
    assert_eq!(app.page(&edit).await.status, 200);
    // Un droit que l'application ne connaît pas est ignoré.
    assert_eq!(
        app.submit(&edit, &[("droit:inconnu", "on")]).await.status,
        303
    );

    let accounts = app
        .get(&format!("/api/v1/auth/comptes?search={email}"))
        .await
        .1;
    let mut accounts = accounts.as_array().unwrap().iter();
    let id = accounts
        .find(|account| account["email"] == email.as_str())
        .unwrap()["id"]
        .clone();
    let account = format!("/administration/auth/comptes/{id}");
    let role = format!("role:{name}");
    assert_eq!(app.submit(&account, &[(&role, "on")]).await.status, 303);
    let page = app.page(&account).await.body;
    assert!(page.contains(&format!("name=\"{role}\" checked")), "{page}");

    let delete = format!("/administration/auth/groupes/{name}/supprimer");
    assert_eq!(app.page(&delete).await.status, 200);
    assert_eq!(app.submit(&delete, &[]).await.status, 303);
    assert_eq!(app.page(&edit).await.status, 404);
    let account = app.get(&format!("/api/v1/auth/comptes/{id}")).await.1;
    assert_eq!(account["roles"].as_array().map(Vec::len), Some(0));
}
