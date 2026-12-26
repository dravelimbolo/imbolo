//! Parcours des comptes dans un navigateur sans JavaScript.

mod support;

use support::App;

const PASSWORD: &str = "une phrase assez longue";
const SIGN_UP: &str = "/auth/pages/inscription";

/// Ouvre le lien reçu et enregistre un mot de passe. Le lien ne sert qu'une fois.
async fn choose_password(app: &mut App, email: &str, password: &str) {
    let token = app.token(email).await;
    let link = format!("/auth/pages/mot-de-passe/choix?jeton={token}");
    assert!(app.page(&link).await.body.contains(email));
    let path = "/auth/pages/mot-de-passe/choix";
    let fields = [("token", token.as_str()), ("password", "court")];
    let refused = app.submit(path, &fields).await;
    assert_eq!(refused.status, 422);
    assert!(refused.body.contains(&token));
    let fields = [("token", token.as_str()), ("password", password)];
    assert_eq!(app.submit(path, &fields).await.status, 303);
    assert!(
        app.page(&link)
            .await
            .body
            .contains("Ce lien ne fonctionne plus")
    );
}

#[tokio::test]
async fn remplace_un_mot_de_passe_oublie() {
    let mut app = App::start();
    let path = "/auth/pages/mot-de-passe/oubli";
    // Sans envoi de messages, la page n'existe pas.
    if app.page(path).await.status == 404 {
        return;
    }
    let (email, new) = (App::unique_email(), "une phrase retrouvée");
    app.register(&email, PASSWORD).await;
    let known = app.submit(path, &[("email", &email)]).await;
    let unknown = app.submit(path, &[("email", &App::unique_email())]).await;
    assert_eq!((known.status, &known.location), (303, &unknown.location));
    choose_password(&mut app, &email, new).await;
    assert_eq!(app.login(&email, PASSWORD).await, 401);
    assert_eq!(app.login(&email, new).await, 200);
}

#[tokio::test]
async fn inscrit_puis_ouvre_le_compte() {
    let mut app = App::start();
    let compte = app.page("/auth/pages/compte").await;
    let connexion = "/auth/pages/connexion?suite=%2Fauth%2Fpages%2Fcompte";
    assert_eq!((compte.status, compte.location.as_str()), (303, connexion));

    let email = App::unique_email();
    if app.page(SIGN_UP).await.status == 403 {
        // Inscription fermée : aucune page ne la propose.
        assert!(
            !app.page("/auth/pages/connexion")
                .await
                .body
                .contains(SIGN_UP)
        );
        assert_eq!(app.submit(SIGN_UP, &[("email", &email)]).await.status, 403);
        app.register(&email, PASSWORD).await;
        assert_eq!(app.login(&email, PASSWORD).await, 200);
    } else {
        sign_up(&mut app, &email).await;
    }
    let compte = app.page("/auth/pages/compte").await;
    assert_eq!(compte.status, 200);
    assert!(compte.body.contains(&email));

    app.submit("/auth/pages/deconnexion", &[]).await;
    assert_eq!(app.page("/auth/pages/compte").await.status, 303);
}

async fn sign_up(app: &mut App, email: &str) {
    assert!(
        app.page("/auth/pages/connexion")
            .await
            .body
            .contains(SIGN_UP)
    );
    let created = app
        .submit(
            "/auth/pages/inscription",
            &[("email", email), ("password", PASSWORD)],
        )
        .await;
    assert_eq!(created.status, 303);
    // Avec les messages, le compte n'existe qu'après l'ouverture du lien.
    if created.location == "/auth/pages/message-envoye" {
        assert_eq!(app.page(&created.location).await.status, 200);
        choose_password(app, email, PASSWORD).await;
        assert_eq!(app.login(email, PASSWORD).await, 200);
    }
}

#[tokio::test]
async fn garde_le_fuseau_choisi() {
    let mut app = App::start();
    let path = "/auth/pages/preferences";
    assert_eq!(app.page(path).await.status, 303);
    let email = App::unique_email();
    app.register(&email, PASSWORD).await;
    assert_eq!(app.login(&email, PASSWORD).await, 200);
    let refused = app.submit(path, &[("zone", "Mars/Olympe")]).await;
    assert_eq!(refused.status, 422);
    assert!(refused.body.contains("id=\"zone-erreur\""));
    assert_eq!(
        app.submit(path, &[("zone", "Asia/Tokyo")]).await.status,
        303
    );
    let page = app.page(path).await.body;
    assert!(page.contains("value=\"Asia/Tokyo\" selected"));
}

#[tokio::test]
async fn reaffiche_une_saisie_refusee_sans_le_mot_de_passe() {
    let mut app = App::start();
    let fields = [("email", "ada"), ("password", "trop court")];
    if app.page(SIGN_UP).await.status == 200 {
        let refused = app.submit(SIGN_UP, &fields).await;
        assert_eq!(refused.status, 422);
        assert!(refused.body.contains("value=\"ada\""));
        assert!(!refused.body.contains("trop court"));
    }
    let refused = app.submit("/auth/pages/connexion", &fields).await;
    assert_eq!(refused.status, 401);
    assert!(refused.body.contains("value=\"ada\""));
    assert!(!refused.body.contains("trop court"));
    assert!(refused.body.contains("adresse ou mot de passe incorrect"));
}

#[tokio::test]
async fn revient_a_la_page_demandee_et_jamais_ailleurs() {
    let mut app = App::start();
    let email = App::unique_email();
    let account = [("email", email.as_str()), ("password", PASSWORD)];
    app.register(&email, PASSWORD).await;
    for (asked, expected) in [
        ("/auth/pages/compte", "/auth/pages/compte"),
        ("https://exemple.test", "/"),
        ("//exemple.test", "/"),
    ] {
        let fields = [account[0], account[1], ("suite", asked)];
        let opened = app.submit("/auth/pages/connexion", &fields).await;
        assert_eq!((opened.status, opened.location.as_str()), (303, expected));
    }
}

#[tokio::test]
async fn change_le_mot_de_passe_et_prepare_un_code() {
    let mut app = App::start();
    let email = App::unique_email();
    app.register(&email, PASSWORD).await;
    assert_eq!(app.login(&email, PASSWORD).await, 200);
    // Seul un fournisseur réglé peut être relié, et seul un fournisseur relié retiré.
    assert_eq!(app.page("/auth/pages/liaison/inconnu").await.status, 404);
    assert_eq!(
        app.page("/auth/pages/liaison/inconnu/retrait").await.status,
        404
    );
    let path = "/auth/pages/double-authentification";
    let prepared = app.submit(path, &[("password", PASSWORD)]).await;
    assert!(prepared.body.contains("<svg"), "{}", prepared.body);
    // Un style écrit dans la page serait bloqué par la politique de sécurité.
    assert!(!prepared.body.contains("style="));
    let path = "/auth/pages/double-authentification/activation";
    assert_eq!(app.submit(path, &[("code", "000")]).await.status, 401);

    let path = "/auth/pages/mot-de-passe";
    let fields = [("current", "faux"), ("new", "une autre phrase longue")];
    assert_eq!(app.submit(path, &fields).await.status, 401);
    let fields = [("current", PASSWORD), ("new", "une autre phrase longue")];
    assert_eq!(app.submit(path, &fields).await.status, 303);
    assert_eq!(app.login(&email, PASSWORD).await, 401);
    assert_eq!(app.login(&email, "une autre phrase longue").await, 200);
}
