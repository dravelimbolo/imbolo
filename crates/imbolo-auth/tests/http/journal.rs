//! Journal de l'administration et suppression d'un compte.

use imbolo_data::sea_orm::{ConnectionTrait, DatabaseConnection};
use serde_json::{Value, json};

use super::{App, CHANGE_CATEGORIES, PASSWORD, SEE};

const ADMINISTRATOR: &str = "ada@exemple.fr";
const MEMBER: &str = "paul@exemple.fr";

fn deed(action: &str, element: &str, fields: &Value) -> Value {
    json!({
        "action": action, "resource": "catalogue.produits", "element": element,
        "title": format!("Lampe {element}"), "fields": fields,
    })
}

async fn count(app: &mut App, path: &str) -> (u16, usize, String) {
    let (status, found) = app.call("GET", path, Value::Null).await;
    let count = found.as_array().map_or(0, Vec::len);
    (status, count, app.total.clone())
}

async fn expect(app: &mut App, method: &str, path: &str, body: Value, expected: u16) {
    let status = app.call(method, path, body).await.0;
    assert_eq!(status, expected, "{method} {path}");
}

pub async fn check(app: &mut App, database: &DatabaseConnection) {
    keeps_a_journal(app, database).await;
    deletes_an_account(app, database).await;
}

/// L'auteur vient de la session, et chacun ne lit que ce qui le concerne.
async fn keeps_a_journal(app: &mut App, database: &DatabaseConnection) {
    app.client = 21;
    assert_eq!(
        app.login(ADMINISTRATOR, "une autre phrase longue").await,
        200
    );
    let account = json!({ "email": MEMBER, "password": PASSWORD });
    let (_, member) = app.call("POST", "/comptes", account).await;
    names_the_author(app).await;
    refuses_wrong_deeds(app).await;

    let administrator = std::mem::take(&mut app.cookie);
    assert_eq!(app.login(MEMBER, PASSWORD).await, 200);
    follows_permissions(app, database, &member["id"]).await;
    app.cookie = administrator;
    assert_eq!(count(app, "/journal?search=PAUL").await.1, 1);
    assert_eq!(count(app, "/journal?action=ajout").await.1, 1);
    forgets_after_a_year(app, database).await;
}

async fn names_the_author(app: &mut App) {
    let added = deed("ajout", "1", &json!([]));
    expect(app, "POST", "/journal", added, 204).await;
    let changed = deed("modification", "1", &json!(["nom", "prix"]));
    expect(app, "POST", "/journal", changed, 204).await;
    let (_, entries) = app.call("GET", "/journal?size=1", Value::Null).await;
    let last = &entries[0];
    assert_eq!(app.total, "2");
    assert_eq!(
        (&last["email"], &last["fields"], &last["action"]),
        (
            &json!(ADMINISTRATOR),
            &json!(["nom", "prix"]),
            &json!("modification")
        )
    );
}

async fn follows_permissions(app: &mut App, database: &DatabaseConnection, id: &Value) {
    let changed = deed("modification", "1", &json!(["nom", "prix"]));
    expect(app, "GET", "/journal?mine=true", Value::Null, 403).await;
    expect(app, "POST", "/journal", changed.clone(), 403).await;
    for right in ["administration.ouvrir", SEE, CHANGE_CATEGORIES] {
        let insert = format!(
            "INSERT INTO auth_account_permissions (account_id, permission) VALUES ({id}, '{right}')"
        );
        database.execute_unprepared(&insert).await.unwrap();
    }
    expect(app, "POST", "/journal", changed, 204).await;
    for (path, expected) in [
        ("/journal", (403, 0)),
        ("/journal?resource=ventes.clients", (403, 0)),
        ("/journal?resource=catalogue.categories", (200, 0)),
        ("/journal?mine=true", (200, 1)),
        ("/journal?resource=catalogue.produits", (200, 3)),
        ("/journal?resource=catalogue.produits&element=2", (200, 0)),
        ("/journal?mine=true&action=suppression", (200, 0)),
        ("/journal?mine=true&action=autre", (422, 0)),
    ] {
        let (status, found, _) = count(app, path).await;
        assert_eq!((status, found), expected, "{path}");
    }
}

async fn refuses_wrong_deeds(app: &mut App) {
    let long = "a".repeat(191);
    let mut signed = deed("ajout", "1", &json!([]));
    signed["email"] = json!("autre@exemple.fr");
    for wrong in [
        deed("lecture", "1", &json!([])),
        deed("ajout", "", &json!([])),
        deed("ajout", &long, &json!([])),
        deed("ajout", "1", &json!(["nom,prix"])),
        deed("ajout", "1", &json!(vec!["a"; 101])),
        deed("ajout", "1", &json!(vec![&long[1..]; 11])),
        signed,
    ] {
        let status = app.call("POST", "/journal", wrong.clone()).await.0;
        assert_eq!(status, 422, "{wrong}");
    }
    assert_eq!(count(app, "/journal").await.1, 2);
}

/// La prochaine action efface celles qui ont plus d'un an.
async fn forgets_after_a_year(app: &mut App, database: &DatabaseConnection) {
    let old = "UPDATE auth_journal SET at = 1000 WHERE action = 'ajout'";
    database.execute_unprepared(old).await.unwrap();
    let removed = deed("suppression", "1", &json!([]));
    assert_eq!(app.call("POST", "/journal", removed).await.0, 204);
    assert_eq!(count(app, "/journal?action=ajout").await.1, 0);
    assert_eq!(count(app, "/journal").await.1, 3);
}

/// Tout ce qui désigne le compte part avec lui, sauf ses actions.
async fn deletes_an_account(app: &mut App, database: &DatabaseConnection) {
    let (_, found) = app
        .call("GET", "/comptes?search=paul@exemple.fr", Value::Null)
        .await;
    let path = format!("/comptes/{}", found[0]["id"]);
    let own = refuses_own_deletion(app).await;

    let administrator = std::mem::take(&mut app.cookie);
    app.client = 22;
    assert_eq!(app.login(MEMBER, PASSWORD).await, 200);
    expect(app, "DELETE", &own, Value::Null, 403).await;
    let session = std::mem::replace(&mut app.cookie, administrator);
    removes_everything(app, database, &path).await;

    let administrator = std::mem::replace(&mut app.cookie, session);
    expect(app, "GET", "/moi", Value::Null, 401).await;
    assert_eq!(app.login(MEMBER, PASSWORD).await, 401);
    app.cookie = administrator;
}

/// Rend l'adresse du compte connecté.
async fn refuses_own_deletion(app: &mut App) -> String {
    let (_, me) = app.call("GET", "/moi", Value::Null).await;
    let own = format!("/comptes/{}", me["id"]);
    expect(app, "DELETE", &own, Value::Null, 409).await;
    expect(app, "DELETE", "/comptes/9999", Value::Null, 404).await;
    own
}

/// La même invitation s'ajoute deux fois : la première a donc bien été effacée.
async fn removes_everything(app: &mut App, database: &DatabaseConnection, path: &str) {
    let invited = format!(
        "INSERT INTO auth_invitations (digest, email, expires_at) VALUES ('essai', '{MEMBER}', 9999999999)"
    );
    database.execute_unprepared(&invited).await.unwrap();
    expect(app, "DELETE", path, Value::Null, 204).await;
    expect(app, "GET", path, Value::Null, 404).await;
    database.execute_unprepared(&invited).await.unwrap();
    assert_eq!(count(app, "/journal?search=paul").await.1, 1);
}
