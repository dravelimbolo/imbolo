//! Comptes et groupes de l'administration, devant une API en mémoire.

#![allow(clippy::unwrap_used)]

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::{Json, Query, State};
use axum::http::{Request, StatusCode, header};
use imbolo_admin::Settings;
use imbolo_runtime::access::cookie::SESSION;
use imbolo_runtime::access::{ADMINISTRATOR, Access, Guard, Identity, Routes};
use imbolo_runtime::input::Path;
use imbolo_runtime::page::{Site, Total};
use imbolo_runtime::{Error, ErrorKind};
use serde::Deserialize;
use serde_json::{Value, json};
use tower::ServiceExt;

const ACCOUNTS: &str = "/administration/auth/comptes";
const GROUPS: &str = "/administration/auth/groupes";
const ONLY: Access = Access::Role(ADMINISTRATOR);

/// Demandes d'écriture reçues par l'API.
type Received = Arc<Mutex<Vec<(String, Value)>>>;

#[derive(Deserialize)]
struct Asked {
    #[serde(default)]
    page: usize,
    size: usize,
    #[serde(default)]
    search: String,
}

/// Quarante-cinq comptes, rendus page par page.
async fn accounts(Query(asked): Query<Asked>) -> (Total, Json<Value>) {
    let all = (1..=45).map(|id| format!("personne{id}@exemple.test"));
    let found: Vec<_> = (1..)
        .zip(all)
        .filter(|(_, email)| email.contains(&asked.search))
        .collect();
    let shown = found.iter().skip(asked.page * asked.size).take(asked.size);
    let shown = shown.map(
        |(id, email)| json!({ "id": id, "email": email, "roles": ["vendeurs"], "permissions": [] }),
    );
    (Total(found.len() as u64), Json(shown.collect()))
}

/// Cent un groupes : le dernier est sur la seconde page de l'API.
async fn groups(Query(asked): Query<Asked>) -> (Total, Json<Value>) {
    let shown = (0..101).skip(asked.page * asked.size).take(asked.size);
    let shown = shown.map(|id| json!({ "name": format!("groupe{id}"), "members": 3, "permissions": ["catalogue.produits.voir"] }));
    (Total(101), Json(shown.collect()))
}

async fn account(Path(id): Path<i64>) -> Result<Json<Value>, Error> {
    if id != 2 {
        return Err(Error::new(ErrorKind::NotFound, "compte introuvable"));
    }
    Ok(Json(json!({
        "id": 2, "email": "ada@exemple.test", "roles": ["ancien", "groupe100"],
        "permissions": ["catalogue.produits.ajouter", "catalogue.produits.voir"],
        "direct_permissions": ["catalogue.produits.ajouter"],
    })))
}

async fn scopes() -> Json<Value> {
    Json(json!([{ "title": "Produits", "permissions": [
        "catalogue.produits.voir", "catalogue.produits.ajouter", "catalogue.produits.exporter",
    ] }]))
}

/// Une création, puis la suppression d'un autre élément.
async fn journal() -> (Total, Json<Value>) {
    let entry = |id: i64, action: &str, element: &str| {
        json!({
            "id": id, "at": "2026-12-26T10:00:00Z", "email": "ada@exemple.test", "action": action,
            "resource": "auth.comptes", "element": element, "title": format!("compte {element}"),
            "fields": ["roles"],
        })
    };
    let entries = [entry(2, "suppression", "3"), entry(1, "modification", "2")];
    (Total(2), Json(json!(entries)))
}

/// Ce que le journal attend pour un élément.
fn noted(
    action: &str,
    resource: &str,
    element: &str,
    title: &str,
    fields: &Value,
) -> (String, Value) {
    let entry = json!({
        "action": action, "resource": resource, "element": element, "title": title, "fields": fields,
    });
    ("journal".to_owned(), entry)
}

fn application() -> (Router, Received) {
    let received = Received::default();
    let keep = |name: &'static str| {
        async move |State(received): State<Received>, body: Option<Json<Value>>| {
            let body = body.map_or(Value::Null, |Json(body)| body);
            if body["email"] == "pris" || body["name"] == "Pris" {
                return Err(Error::invalid_fields([
                    ("email", "est déjà pris".to_owned()),
                    ("name", "est mal écrit".to_owned()),
                ]));
            }
            if body["roles"] == json!([]) {
                return Err(Error::new(
                    ErrorKind::Conflict,
                    "un autre administrateur doit retirer ce rôle",
                ));
            }
            received.lock().unwrap().push((name.to_owned(), body));
            Ok((StatusCode::OK, Json(json!({ "id": 2 }))))
        }
    };
    let registration = async || Json(json!({ "open": false, "by_message": false }));
    let api = Routes::new()
        .get("/auth/inscription", Access::Public, registration)
        .get("/auth/droits", ONLY, scopes)
        .get("/auth/comptes", ONLY, accounts)
        .post("/auth/comptes", ONLY, keep("compte"))
        .get("/auth/comptes/{id}", ONLY, account)
        .put("/auth/comptes/{id}/roles", ONLY, keep("roles"))
        .put("/auth/comptes/{id}/droits", ONLY, keep("droits"))
        .get("/auth/groupes", ONLY, groups)
        .post("/auth/groupes", ONLY, keep("groupe"))
        .put(
            "/auth/groupes/{name}/droits",
            ONLY,
            keep("droits du groupe"),
        )
        .delete("/auth/groupes/{name}", ONLY, keep("suppression"))
        .delete("/auth/comptes/{id}", ONLY, keep("suppression du compte"))
        .get("/auth/journal", ONLY, journal)
        .post("/auth/journal", ONLY, keep("journal"))
        .with_state(Arc::clone(&received));
    let guard = Guard::new(|token: String| async move {
        let permissions = vec!["administration.ouvrir".to_owned()];
        Ok(Identity {
            id: 7,
            roles: vec![token],
            permissions,
        })
    });
    let public = api.into_router(guard.clone());
    let site = Site::new(public.clone(), &[]);
    let space = imbolo_admin::router(site, "essai", &[], Settings::new(), guard);
    (public.merge(space), received)
}

struct Answer {
    status: u16,
    location: String,
    body: String,
}

async fn ask(application: &Router, role: &str, path: &str, form: Option<&str>) -> Answer {
    let request = Request::builder()
        .method(if form.is_some() { "POST" } else { "GET" })
        .uri(path)
        .header("sec-fetch-site", "same-origin")
        .header(header::COOKIE, format!("{}={role}", SESSION.name()))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(form.unwrap_or_default().to_owned()))
        .unwrap();
    let response = application.clone().oneshot(request).await.unwrap();
    let location = response.headers().get(header::LOCATION);
    let location = location
        .map_or("", |path| path.to_str().unwrap())
        .to_owned();
    let status = response.status().as_u16();
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    Answer {
        status,
        location,
        body: String::from_utf8(body.to_vec()).unwrap(),
    }
}

#[tokio::test]
async fn les_comptes_ont_des_pages_et_une_recherche() {
    let (application, _) = application();
    let first = ask(&application, "admin", ACCOUNTS, None).await;
    assert_eq!(first.status, 200);
    assert!(first.body.contains("1 à 20 sur 45") && first.body.contains("vendeurs"));
    assert!(
        first.body.contains(&format!("{ACCOUNTS}?page=1")),
        "{}",
        first.body
    );
    assert!(first.body.contains(&format!("href=\"{ACCOUNTS}/20\"")));
    let last = ask(&application, "admin", &format!("{ACCOUNTS}?page=2"), None).await;
    assert!(last.body.contains("41 à 45 sur 45") && !last.body.contains("rel=\"next\""));
    let found = ask(
        &application,
        "admin",
        &format!("{ACCOUNTS}?search=personne4"),
        None,
    )
    .await;
    assert!(found.body.contains("1 à 7 sur 7"));
    let groups = ask(&application, "admin", GROUPS, None).await;
    assert!(groups.body.contains("1 à 20 sur 101"));
    assert!(groups.body.contains(&format!("href=\"{GROUPS}/groupe0\"")));
    let home = ask(&application, "admin", "/administration", None).await;
    assert!(home.body.contains(ACCOUNTS));
}

#[tokio::test]
async fn sans_le_role_rien_ne_s_ouvre() {
    let (application, received) = application();
    let home = ask(&application, "autre", "/administration", None).await;
    assert_eq!(home.status, 200);
    assert!(!home.body.contains("/administration/auth/"));
    for path in [
        ACCOUNTS.to_owned(),
        format!("{ACCOUNTS}/ajouter"),
        format!("{ACCOUNTS}/2"),
        GROUPS.to_owned(),
        format!("{GROUPS}/groupe1"),
        format!("{GROUPS}/groupe1/supprimer"),
        format!("{GROUPS}/groupe1/historique"),
        format!("{ACCOUNTS}/2/supprimer"),
        format!("{ACCOUNTS}/2/historique"),
        format!("{ACCOUNTS}/suppression-groupee?id=2"),
        "/administration/auth/journal".to_owned(),
    ] {
        assert_eq!(
            ask(&application, "autre", &path, None).await.status,
            403,
            "{path}"
        );
    }
    for path in [
        format!("{ACCOUNTS}/ajouter"),
        format!("{ACCOUNTS}/2"),
        format!("{GROUPS}/ajouter"),
        format!("{GROUPS}/groupe1"),
        format!("{GROUPS}/groupe1/supprimer"),
        format!("{ACCOUNTS}/2/supprimer"),
        format!("{ACCOUNTS}/suppression-groupee"),
    ] {
        let refused = ask(
            &application,
            "autre",
            &path,
            Some("email=a&password=b&name=c&id=2"),
        )
        .await;
        assert_eq!(refused.status, 403, "{path}");
    }
    assert!(received.lock().unwrap().is_empty());
}

#[tokio::test]
async fn cree_un_compte_puis_ouvre_ses_droits() {
    let (application, received) = application();
    let add = format!("{ACCOUNTS}/ajouter");
    let page = ask(&application, "admin", &add, None).await;
    assert!(page.body.contains("name=\"password\""));
    let refused = ask(
        &application,
        "admin",
        &add,
        Some("email=pris&password=tres-secret"),
    )
    .await;
    assert_eq!(refused.status, 422);
    assert!(refused.body.contains("est déjà pris") && refused.body.contains("value=\"pris\""));
    assert!(!refused.body.contains("tres-secret"));
    let created = ask(
        &application,
        "admin",
        &add,
        Some("email=ada&password=tres-secret"),
    )
    .await;
    assert_eq!(
        (created.status, created.location.as_str()),
        (303, "/administration/auth/comptes/2?avis=cree")
    );
    let expected = json!({ "email": "ada", "password": "tres-secret" });
    let expected = [
        ("compte".to_owned(), expected),
        noted("ajout", "auth.comptes", "2", "ada", &json!([])),
    ];
    assert_eq!(*received.lock().unwrap(), expected);
}

#[tokio::test]
async fn garde_les_roles_et_n_envoie_que_des_droits_connus() {
    let (application, received) = application();
    let path = format!("{ACCOUNTS}/2");
    let page = ask(&application, "admin", &path, None).await.body;
    for (name, is_checked) in [
        ("role:admin", false),
        ("role:ancien", true),
        ("role:groupe100", true),
        ("role:groupe3", false),
        ("droit:catalogue.produits.ajouter", true),
        ("droit:catalogue.produits.voir", false),
    ] {
        let (_, after) = page.split_once(&format!("name=\"{name}\"")).unwrap();
        assert_eq!(
            after.split('>').next().unwrap().contains(" checked"),
            is_checked,
            "{name}"
        );
    }
    assert!(page.contains("par un groupe") && page.contains("Autres droits"));
    let form = "role%3Aancien=on&droit%3Acatalogue.produits.exporter=on&droit%3Ainconnu=on&role%3Ainconnu=on";
    let saved = ask(&application, "admin", &path, Some(form)).await;
    assert_eq!(
        (saved.status, saved.location),
        (303, format!("{ACCOUNTS}?avis=modifie"))
    );
    let expected = [
        ("roles".to_owned(), json!({ "roles": ["ancien"] })),
        (
            "droits".to_owned(),
            json!({ "permissions": ["catalogue.produits.exporter"] }),
        ),
        noted(
            "modification",
            "auth.comptes",
            "2",
            "ada@exemple.test",
            &json!(["roles", "permissions"]),
        ),
    ];
    assert_eq!(*received.lock().unwrap(), expected);

    // Un rôle refusé n'enregistre pas non plus les droits, et la saisie reste.
    let form = "droit%3Acatalogue.produits.voir=on";
    let refused = ask(&application, "admin", &path, Some(form)).await;
    assert_eq!(refused.status, 409);
    assert!(
        refused
            .body
            .contains("un autre administrateur doit retirer ce rôle")
    );
    assert!(
        refused.body.contains(
            "name=\"droit:catalogue.produits.voir\" aria-label=\"Produits : Voir\" checked"
        )
    );
    assert_eq!(received.lock().unwrap().len(), 3);
}

#[tokio::test]
async fn gere_un_groupe() {
    let (application, received) = application();
    let add = format!("{GROUPS}/ajouter");
    let refused = ask(&application, "admin", &add, Some("name=Pris")).await;
    assert_eq!(refused.status, 422);
    assert!(refused.body.contains("est mal écrit") && refused.body.contains("value=\"Pris\""));
    let right = "droit%3Acatalogue.produits.voir=on";
    let created = ask(
        &application,
        "admin",
        &add,
        Some(&format!("name=vendeurs&{right}")),
    )
    .await;
    assert_eq!(created.status, 303);
    let group = format!("{GROUPS}/groupe100");
    assert_eq!(
        ask(&application, "admin", &group, Some(right)).await.status,
        303
    );
    let removal = format!("{group}/supprimer");
    let page = ask(&application, "admin", &removal, None).await;
    assert!(page.body.contains("perdent aussitôt les droits du groupe"));
    assert_eq!(
        ask(&application, "admin", &removal, Some("")).await.status,
        303
    );
    let expected = [
        (
            "groupe".to_owned(),
            json!({ "name": "vendeurs", "permissions": ["catalogue.produits.voir"] }),
        ),
        noted("ajout", "auth.groupes", "vendeurs", "vendeurs", &json!([])),
        (
            "droits du groupe".to_owned(),
            json!({ "permissions": ["catalogue.produits.voir"] }),
        ),
        ("suppression".to_owned(), Value::Null),
        noted(
            "suppression",
            "auth.groupes",
            "groupe100",
            "groupe100",
            &json!([]),
        ),
    ];
    assert_eq!(*received.lock().unwrap(), expected);
    // Un nom hostile n'atteint jamais l'API.
    for name in ["inconnu", "..%2Fcomptes%2F2", "groupe1%3Fa"] {
        for path in [
            format!("{GROUPS}/{name}"),
            format!("{GROUPS}/{name}/supprimer"),
        ] {
            assert_eq!(
                ask(&application, "admin", &path, Some(right)).await.status,
                404,
                "{path}"
            );
        }
    }
    assert_eq!(received.lock().unwrap().len(), 5);
}

#[tokio::test]
async fn supprime_un_compte_apres_confirmation() {
    let (application, received) = application();
    let path = format!("{ACCOUNTS}/2/supprimer");
    let page = ask(&application, "admin", &path, None).await;
    assert!(page.body.contains("Ses sessions se ferment aussitôt"));
    let removed = ask(&application, "admin", &path, Some("")).await;
    assert_eq!(
        (removed.status, removed.location),
        (303, format!("{ACCOUNTS}?avis=supprime"))
    );
    let expected = [
        ("suppression du compte".to_owned(), Value::Null),
        noted(
            "suppression",
            "auth.comptes",
            "2",
            "ada@exemple.test",
            &json!([]),
        ),
    ];
    assert_eq!(*received.lock().unwrap(), expected);
}

#[tokio::test]
async fn montre_le_journal_et_ce_qu_il_reste_a_ouvrir() {
    let (application, _) = application();
    let journal = ask(&application, "admin", "/administration/auth/journal", None).await;
    assert_eq!(journal.status, 200, "{}", journal.body);
    // L'élément supprimé garde son nom, sans lien vers une page disparue.
    assert!(journal.body.contains("compte 3") && journal.body.contains("Suppression"));
    assert!(!journal.body.contains(&format!("{ACCOUNTS}/3")));
    assert!(journal.body.contains(&format!("href=\"{ACCOUNTS}/2\"")));
    assert!(!journal.body.contains("name=\"id\""));
    let home = ask(&application, "admin", "/administration", None)
        .await
        .body;
    assert!(home.contains("Reprendre") && home.contains("ada@exemple.test"));
    let history = format!("{ACCOUNTS}/2/historique");
    let history = ask(&application, "admin", &history, None).await.body;
    assert!(
        history.contains("Modification</strong> : Groupes"),
        "{history}"
    );
}
