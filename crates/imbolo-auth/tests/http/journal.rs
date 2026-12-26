//! Journal et suppression d'un compte.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use imbolo_auth::journal::{Action, Deed};
use imbolo_auth::{Accounts, Settings};
use imbolo_data::sea_orm::{ConnectionTrait, DatabaseConnection};
use imbolo_runtime::ErrorKind;
use serde_json::{Value, json};

use super::{App, CHANGE_CATEGORIES, PASSWORD, SEE};

const ADMINISTRATOR: &str = "ada@exemple.fr";
const MEMBER: &str = "paul@exemple.fr";

fn deed(action: Action, element: &str, fields: &[&str]) -> Deed {
    Deed {
        action,
        resource: "catalogue.produits".to_owned(),
        element: element.to_owned(),
        title: format!("Lampe {element}"),
        fields: fields.iter().map(ToString::to_string).collect(),
    }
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
    let administrator = app.call("GET", "/moi", Value::Null).await.1["id"].clone();
    let administrator = administrator.as_i64().unwrap();
    let member = follows_an_account(app, database).await;
    names_the_author(app, administrator).await;
    refuses_wrong_deeds(app, administrator).await;

    let session = std::mem::take(&mut app.cookie);
    assert_eq!(app.login(MEMBER, PASSWORD).await, 200);
    follows_permissions(app, database, member).await;
    app.cookie = session;
    assert_eq!(count(app, "/journal?search=PAUL").await.1, 1);
    assert_eq!(count(app, "/journal?action=ajout").await.1, 1);
    forgets_old_deeds(app, database, administrator).await;
}

/// Chaque action réussie donne une ligne, avec le nom des champs changés. Rend le compte créé.
async fn follows_an_account(app: &mut App, database: &DatabaseConnection) -> i64 {
    let clear = "DELETE FROM auth_journal";
    database.execute_unprepared(clear).await.unwrap();
    let account = json!({ "email": MEMBER, "password": PASSWORD });
    let (_, member) = app.call("POST", "/comptes", account.clone()).await;
    let path = format!("/comptes/{}", member["id"]);
    let (roles, rights) = (
        json!({ "roles": ["lecteurs"] }),
        json!({ "permissions": [SEE] }),
    );
    let nothing = (json!({ "roles": [] }), json!({ "permissions": [] }));
    for (method, path, body, expected) in [
        ("POST", "/comptes".to_owned(), account, 409),
        ("PUT", format!("{path}/roles"), roles.clone(), 200),
        // Enregistrer la même valeur n'est pas un changement.
        ("PUT", format!("{path}/roles"), roles, 200),
        ("PUT", format!("{path}/droits"), rights, 200),
        ("PUT", format!("{path}/roles"), nothing.0, 200),
        ("PUT", format!("{path}/droits"), nothing.1, 200),
        (
            "PUT",
            "/comptes/9999/droits".to_owned(),
            json!({ "permissions": [] }),
            404,
        ),
    ] {
        expect(app, method, &path, body, expected).await;
    }
    let (_, entries) = app.call("GET", "/journal", Value::Null).await;
    let entries = entries.as_array().unwrap().iter().rev();
    let found: Vec<_> = entries
        .map(|entry| {
            assert_eq!(
                (&entry["title"], &entry["email"]),
                (&json!(MEMBER), &json!(ADMINISTRATOR))
            );
            assert_eq!(entry["resource"], "auth.comptes");
            format!("{} {}", entry["action"], entry["fields"]).replace('"', "")
        })
        .collect();
    let expected = [
        "ajout []",
        "modification [roles]",
        "modification [permissions]",
        "modification [roles]",
        "modification [permissions]",
    ];
    assert_eq!(found, expected);
    // Seul le code écrit dans le journal : aucune adresse ne le permet.
    expect(app, "POST", "/journal", json!({}), 405).await;
    database.execute_unprepared(clear).await.unwrap();
    member["id"].as_i64().unwrap()
}

async fn names_the_author(app: &mut App, author: i64) {
    let added = deed(Action::Addition, "1", &[]);
    app.accounts.note(author, added).await.unwrap();
    let changed = deed(Action::Change, "1", &["nom", "prix"]);
    app.accounts.note(author, changed).await.unwrap();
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

async fn follows_permissions(app: &mut App, database: &DatabaseConnection, id: i64) {
    expect(app, "GET", "/journal?mine=true", Value::Null, 403).await;
    for right in ["administration.ouvrir", SEE, CHANGE_CATEGORIES] {
        let insert = format!(
            "INSERT INTO auth_account_permissions (account_id, permission) VALUES ({id}, '{right}')"
        );
        database.execute_unprepared(&insert).await.unwrap();
    }
    let changed = deed(Action::Change, "1", &["nom", "prix"]);
    app.accounts.note(id, changed).await.unwrap();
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

async fn refuses_wrong_deeds(app: &mut App, author: i64) {
    let long = "a".repeat(191);
    for wrong in [
        deed(Action::Addition, &long, &[]),
        deed(Action::Addition, "1", &["nom,prix"]),
        deed(Action::Addition, "1", &["a"; 101]),
        deed(Action::Addition, "1", &[&long[1..]; 11]),
    ] {
        let refused = app.accounts.note(author, wrong).await.unwrap_err();
        assert_eq!(refused.kind, ErrorKind::Invalid);
    }
    let unknown = app
        .accounts
        .note(9999, deed(Action::Addition, "1", &[]))
        .await;
    assert_eq!(unknown.unwrap_err().kind, ErrorKind::NotFound);
    assert_eq!(count(app, "/journal").await.1, 2);
}

/// La prochaine action efface celles qui dépassent la durée choisie, un an par défaut.
async fn forgets_old_deeds(app: &mut App, database: &DatabaseConnection, author: i64) {
    let day = 24 * 60 * 60;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let age = async |action: &str, days: u64| {
        let at = now - days * day;
        let old = format!("UPDATE auth_journal SET at = {at} WHERE action = '{action}'");
        database.execute_unprepared(&old).await.unwrap();
    };
    age("ajout", 366).await;
    age("modification", 40).await;
    // Un élément sans numéro connu est accepté.
    let removed = || deed(Action::Removal, "", &[]);
    app.accounts.note(author, removed()).await.unwrap();
    assert_eq!(count(app, "/journal?action=ajout").await.1, 0);
    assert_eq!(count(app, "/journal").await.1, 3);
    let month = Settings {
        journal: Duration::from_secs(30 * day),
        ..Settings::default()
    };
    let brief = Accounts::new(database.clone(), month);
    brief.note(author, removed()).await.unwrap();
    assert_eq!(count(app, "/journal?action=modification").await.1, 0);
    assert_eq!(count(app, "/journal").await.1, 2);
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
