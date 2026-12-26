//! Lecture et écriture des éléments d'une collection.

use imbolo_runtime::Result;
use mongodb::bson::{Document, doc};
use mongodb::options::ReturnDocument;
use mongodb::{Collection, Database};
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::{Filter, error};

/// Dernier identifiant donné dans chaque collection.
pub(super) const COUNTERS: &str = "fw_counters";

/// Éléments d'une collection. `T` écrit son identifiant dans `_id`.
#[derive(Debug, Clone)]
pub struct Items<T: Send + Sync> {
    items: Collection<T>,
    counters: Collection<Document>,
}

impl<T: Serialize + DeserializeOwned + Send + Sync> Items<T> {
    /// Ouvre une collection.
    #[must_use]
    pub fn new(database: &Database, name: &str) -> Self {
        Self {
            items: database.collection(name),
            counters: database.collection(COUNTERS),
        }
    }

    /// Collection elle-même, pour une demande que ce type ne prévoit pas.
    #[must_use]
    pub const fn collection(&self) -> &Collection<T> {
        &self.items
    }

    /// Lit une page, triée sur un champ puis sur l'identifiant. Sans champ, l'ordre est celui des
    /// identifiants.
    ///
    /// Une valeur absente vient toujours en dernier. Un texte se trie sans tenir compte des
    /// majuscules sans accent.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la base ne répond pas.
    pub async fn list(
        &self,
        filter: &Filter,
        order: Option<(&str, bool)>,
        page: u64,
        size: u64,
    ) -> Result<Vec<T>> {
        let mut steps = vec![doc! { "$match": filter.document() }];
        steps.extend(sorted(order));
        // Au-delà, aucune collection n'a d'élément.
        let start = i64::try_from(page.saturating_mul(size)).unwrap_or(i64::MAX);
        steps.push(doc! { "$skip": start });
        steps.push(doc! { "$limit": i64::try_from(size.max(1)).unwrap_or(i64::MAX) });
        let found = self.items.aggregate(steps).with_type::<T>().await;
        let mut found = found.map_err(|e| error(&e))?;
        let mut items = Vec::new();
        while found.advance().await.map_err(|e| error(&e))? {
            items.push(found.deserialize_current().map_err(|e| error(&e))?);
        }
        Ok(items)
    }

    /// Nombre d'éléments qui répondent aux critères.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la base ne répond pas.
    pub async fn count(&self, filter: &Filter) -> Result<u64> {
        let total = self.items.count_documents(filter.document()).await;
        total.map_err(|e| error(&e))
    }

    /// Lit un élément.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la base ne répond pas.
    pub async fn find(&self, id: i64) -> Result<Option<T>> {
        let found = self.items.find_one(doc! { "_id": id }).await;
        found.map_err(|e| error(&e))
    }

    /// Ajoute l'élément que `build` fait avec son nouvel identifiant.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si une valeur unique est déjà prise ou si la base ne répond pas.
    pub async fn insert(&self, build: impl FnOnce(i64) -> T + Send) -> Result<T> {
        let item = build(self.next().await?);
        self.items.insert_one(&item).await.map_err(|e| error(&e))?;
        Ok(item)
    }

    /// Remplace un élément. Rend `false` s'il n'existe pas.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si une valeur unique est déjà prise ou si la base ne répond pas.
    pub async fn replace(&self, id: i64, item: &T) -> Result<bool> {
        let replaced = self.items.replace_one(doc! { "_id": id }, item).await;
        Ok(replaced.map_err(|e| error(&e))?.matched_count > 0)
    }

    /// Supprime un élément. Rend `false` s'il n'existe pas.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la base ne répond pas.
    pub async fn delete(&self, id: i64) -> Result<bool> {
        let deleted = self.items.delete_one(doc! { "_id": id }).await;
        Ok(deleted.map_err(|e| error(&e))?.deleted_count > 0)
    }

    /// Identifiant suivant. Il n'est jamais redonné, même après une suppression.
    async fn next(&self) -> Result<i64> {
        let name = self.items.name();
        let update = doc! { "$inc": { "value": 1_i64 } };
        let counter = self
            .counters
            .find_one_and_update(doc! { "_id": name }, update)
            .upsert(true)
            .return_document(ReturnDocument::After)
            .await;
        let counter = counter.map_err(|e| error(&e))?.unwrap_or_default();
        counter.get_i64("value").map_err(|cause| {
            tracing::error!("compteur de {name} illisible : {cause}");
            imbolo_runtime::Error::new(
                imbolo_runtime::ErrorKind::Internal,
                "identifiant impossible à créer",
            )
        })
    }
}

/// Le champ temporaire porte la valeur à comparer : absente en dernier, texte en minuscules.
fn sorted(order: Option<(&str, bool)>) -> Vec<Document> {
    let Some((field, is_descending)) = order else {
        return vec![doc! { "$sort": { "_id": 1 } }];
    };
    let value = format!("${field}");
    let is_text = doc! { "$eq": [{ "$type": &value }, "string"] };
    let key = doc! {
        "is_absent": { "$lte": [&value, null] },
        "value": { "$cond": [is_text, { "$toLower": &value }, &value] },
    };
    let direction = if is_descending { -1 } else { 1 };
    vec![
        doc! { "$addFields": { KEY: key } },
        doc! { "$sort": { format!("{KEY}.is_absent"): 1, format!("{KEY}.value"): direction, "_id": 1 } },
        doc! { "$unset": KEY },
    ]
}

const KEY: &str = "fw_sort";
