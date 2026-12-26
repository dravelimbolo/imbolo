//! Éléments d'un module dans un vrai serveur MongoDB.
//!
//! L'adresse vient de `FW_TEST_MONGODB_URL` ; `FW_TEST_ALL_DATABASES` la rend obligatoire.

#![cfg(feature = "mongodb")]
#![allow(clippy::unwrap_used)]

use async_trait::async_trait;
use imbolo_data::decimal::DecimalColumn;
use imbolo_data::mongo::{self, Database, Filter, Index, Items, Migration, Migrations};
use imbolo_data::time::{DateColumn, InstantColumn, TimeColumn};
use imbolo_runtime::ErrorKind;
use serde::{Deserialize, Serialize};

const NAME: &str = "annuaire_membres";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Member {
    #[serde(rename = "_id")]
    id: i64,
    nom: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    courriel: Option<String>,
    actif: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    prix: Option<DecimalColumn<2>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    naissance: Option<DateColumn>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    heure: Option<TimeColumn>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    inscrit: Option<InstantColumn>,
}

struct Create;

#[async_trait]
impl Migration for Create {
    fn name(&self) -> &'static str {
        "m20261226_000001_creer_membres"
    }

    async fn up(&self, database: &Database) -> mongo::Result<()> {
        mongo::create(
            database,
            NAME,
            &[Index::unique("courriel"), Index::plain("actif")],
        )
        .await
    }

    async fn down(&self, database: &Database) -> mongo::Result<()> {
        mongo::drop(database, NAME).await
    }
}

fn migrations() -> Migrations {
    vec![Box::new(Create)]
}

fn member(nom: &str, courriel: Option<&str>) -> Member {
    Member {
        id: 0,
        nom: nom.to_owned(),
        courriel: courriel.map(str::to_owned),
        actif: true,
        prix: None,
        naissance: None,
        heure: None,
        inscrit: None,
    }
}

async fn add(items: &Items<Member>, member: Member) -> imbolo_runtime::Result<Member> {
    items.insert(|id| Member { id, ..member }).await
}

async fn names(items: &Items<Member>, filter: Filter, order: Option<(&str, bool)>) -> Vec<String> {
    let found = items.list(&filter, order, 0, 100).await.unwrap();
    assert_eq!(items.count(&filter).await.unwrap(), found.len() as u64);
    found.into_iter().map(|member| member.nom).collect()
}

async fn keeps_every_type(items: &Items<Member>) {
    let full = Member {
        prix: Some(1250.into()),
        naissance: Some(
            "1815-12-10"
                .parse::<imbolo_runtime::time::Date>()
                .unwrap()
                .into(),
        ),
        heure: Some(
            "08:30"
                .parse::<imbolo_runtime::time::Time>()
                .unwrap()
                .into(),
        ),
        inscrit: Some(
            "1969-12-31T23:59:59Z"
                .parse::<imbolo_runtime::time::Instant>()
                .unwrap()
                .into(),
        ),
        ..member("Ada (1.0)", Some("ada@exemple.fr"))
    };
    let saved = add(items, full).await.unwrap();
    assert_eq!(saved.id, 1);
    assert_eq!(items.find(1).await.unwrap(), Some(saved));
    assert_eq!(items.find(99).await.unwrap(), None);
}

/// Deux membres peuvent ne pas avoir de courriel, jamais partager le même.
async fn refuses_a_taken_value(items: &Items<Member>) {
    let second = add(items, member("émile", None)).await.unwrap();
    add(items, member("bob", None)).await.unwrap();
    let taken = member("Eve", Some("ada@exemple.fr"));
    let added = add(items, taken.clone()).await.unwrap_err();
    let changed = Member {
        id: second.id,
        ..taken
    };
    let changed = items.replace(second.id, &changed).await.unwrap_err();
    for error in [added, changed] {
        assert_eq!(error.kind, ErrorKind::Conflict);
        assert_eq!(error.fields["courriel"], "cette valeur existe déjà");
    }
}

async fn searches(items: &Items<Member>) {
    let long = "a".repeat(40_000);
    for (text, expected) in [
        ("ÉMILE", vec!["émile"]),
        ("(1.0)", vec!["Ada (1.0)"]),
        ("EXEMPLE.fr", vec!["Ada (1.0)"]),
        (".*", vec![]),
        ("a\0", vec![]),
        (&long, vec![]),
    ] {
        let filter = Filter::new().containing(text, &["nom", "courriel"]);
        assert_eq!(names(items, filter, None).await, expected);
    }
    let inactive = Filter::new().equal("actif", Some(false));
    assert!(names(items, inactive, None).await.is_empty());
}

/// Une valeur absente reste en dernier dans les deux sens.
async fn sorts(items: &Items<Member>) {
    let created = ["Ada (1.0)", "émile", "bob"];
    for (order, expected) in [
        (None, created),
        (Some(("nom", false)), ["Ada (1.0)", "bob", "émile"]),
        (Some(("nom", true)), ["émile", "bob", "Ada (1.0)"]),
        (Some(("prix", false)), created),
        (Some(("prix", true)), created),
    ] {
        assert_eq!(names(items, Filter::new(), order).await, expected);
    }
    for (page, size, expected) in [(1, 2, 1), (u64::MAX, 100, 0)] {
        let found = items.list(&Filter::new(), None, page, size).await.unwrap();
        assert_eq!(found.len(), expected);
    }
}

async fn changes_and_removes(items: &Items<Member>) {
    let ada = Member {
        id: 1,
        ..member("Ada", None)
    };
    assert!(items.replace(1, &ada).await.unwrap());
    // Le courriel retiré est de nouveau libre.
    add(items, member("Eve", Some("ada@exemple.fr")))
        .await
        .unwrap();
    assert!(!items.replace(99, &Member { id: 99, ..ada }).await.unwrap());
    assert!(items.delete(1).await.unwrap());
    assert!(!items.delete(1).await.unwrap());
}

async fn gives_different_identifiers(items: &Items<Member>) {
    let mut tasks = tokio::task::JoinSet::new();
    for _ in 0..20 {
        let items = items.clone();
        tasks.spawn(async move { add(&items, member("Zoé", None)).await.unwrap().id });
    }
    let found: std::collections::BTreeSet<_> = tasks.join_all().await.into_iter().collect();
    assert_eq!(found.len(), 20);
}

async fn applies_once(database: &Database) {
    // Deux applications démarrent ensemble : la seconde ne refait rien et n'échoue pas.
    let list = migrations();
    let (first, second) = tokio::join!(
        mongo::apply(database, "annuaire", &list),
        mongo::apply(database, "annuaire", &list)
    );
    assert_eq!(first.unwrap() + second.unwrap(), 1);
    assert!(mongo::status(database, "annuaire", &list).await.unwrap()[0].applied);
}

async fn recreates(database: &Database, items: &Items<Member>) {
    mongo::revert(database, "annuaire", &migrations(), 1)
        .await
        .unwrap();
    assert!(
        !mongo::status(database, "annuaire", &migrations())
            .await
            .unwrap()[0]
            .applied
    );
    let left = database.list_collection_names().await.unwrap();
    assert!(!left.contains(&NAME.to_owned()), "{left:?}");
    // Les identifiants recommencent avec la collection.
    mongo::apply(database, "annuaire", &migrations())
        .await
        .unwrap();
    assert_eq!(add(items, member("Ada", None)).await.unwrap().id, 1);
}

#[tokio::test]
async fn garde_les_elements_d_un_module() {
    let Ok(url) = std::env::var("FW_TEST_MONGODB_URL") else {
        assert!(
            std::env::var_os("FW_TEST_ALL_DATABASES").is_none(),
            "FW_TEST_MONGODB_URL est obligatoire"
        );
        return;
    };
    let database = mongo::mongodb::Client::with_uri_str(&url).await.unwrap();
    let database = database.default_database().unwrap();
    database.drop().await.unwrap();
    applies_once(&database).await;
    let items = Items::new(&database, NAME);
    keeps_every_type(&items).await;
    refuses_a_taken_value(&items).await;
    searches(&items).await;
    sorts(&items).await;
    changes_and_removes(&items).await;
    gives_different_identifiers(&items).await;

    recreates(&database, &items).await;
    database.drop().await.unwrap();
}
