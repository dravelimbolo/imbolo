//! Données d'un module dans MongoDB.
//!
//! Chaque élément est un document, avec un identifiant entier comme dans les bases SQL : les
//! adresses de l'API et les écrans restent les mêmes.

mod column;
mod filter;
mod items;
mod migration;

use std::env;
use std::time::Duration;

use imbolo_runtime::{Error, ErrorKind};
use mongodb::error::{ErrorKind as Cause, WriteFailure};
use mongodb::options::ClientOptions;
use mongodb::{Client, bson};
use sea_orm::DbErr;

pub use filter::Filter;
pub use items::Items;
pub use migration::{Index, Migration, Migrations, create, drop};
pub use migration::{apply, revert, status};
pub use mongodb;
pub use mongodb::Database;
pub use mongodb::error::Result;

use crate::connection::{AUTO_MIGRATE_VARIABLE, DESCRIPTION_VARIABLE, is_enabled};
use crate::{DataError, url_variable};

/// Attente d'un serveur avant de déclarer la base injoignable.
const PATIENCE: Duration = Duration::from_secs(5);
/// Adresse valide d'une base qui n'est jamais jointe.
const UNUSED_URL: &str = "mongodb://127.0.0.1/description";
const DUPLICATE: i32 = 11_000;
/// Début du nom d'un index qui refuse deux valeurs égales. Le nom du champ suit.
const UNIQUE: &str = "unique_";

/// Ouvre la base d'un module et applique ses migrations si l'environnement le demande.
///
/// # Errors
///
/// Renvoie une erreur si l'adresse est absente ou mal écrite, si la base ne répond pas ou si une
/// migration échoue.
pub async fn open(
    module: &str,
    migrations: fn() -> Migrations,
) -> std::result::Result<Database, DataError> {
    if is_enabled(DESCRIPTION_VARIABLE) {
        return client(UNUSED_URL, DESCRIPTION_VARIABLE).await;
    }
    let database = connect(module).await?;
    if is_enabled(AUTO_MIGRATE_VARIABLE) {
        let applied = apply(&database, module, &migrations()).await;
        applied.map_err(|source| DataError::Migration {
            module: module.to_owned(),
            source,
        })?;
    }
    Ok(database)
}

/// Ouvre la base d'un module et vérifie qu'elle répond.
pub(crate) async fn connect(module: &str) -> std::result::Result<Database, DataError> {
    let variable = url_variable(module);
    let url = env::var(&variable).map_err(|_| DataError::MissingUrl(variable.clone()))?;
    if !["mongodb://", "mongodb+srv://"]
        .iter()
        .any(|scheme| url.starts_with(scheme))
    {
        return Err(DataError::WrongKind(variable));
    }
    let database = client(&url, &variable).await?;
    // Le pilote ne joint la base qu'à la première demande : une panne se verrait trop tard.
    let answer = database.run_command(bson::doc! { "ping": 1 }).await;
    answer.map_err(|source| DataError::Connection {
        variable,
        source: failure(&source),
    })?;
    Ok(database)
}

/// Prépare le pilote. L'adresse, qui contient un mot de passe, n'est jamais citée.
async fn client(url: &str, variable: &str) -> std::result::Result<Database, DataError> {
    let refused = |reason: &str| DataError::Connection {
        variable: variable.to_owned(),
        source: DbErr::Custom(reason.to_owned()),
    };
    let options = ClientOptions::parse(url).await;
    let mut options = options.map_err(|_| refused("adresse mal écrite ou introuvable"))?;
    options.server_selection_timeout.get_or_insert(PATIENCE);
    let name = options.default_database.clone();
    let name = name.ok_or_else(|| refused("le nom de la base manque à la fin de l'adresse"))?;
    let client = Client::with_options(options).map_err(|_| refused("adresse refusée"))?;
    Ok(client.database(&name))
}

/// Réunit les erreurs de migration des deux familles de bases.
fn failure(cause: &mongodb::error::Error) -> DbErr {
    if let Cause::ServerSelection { .. } = cause.kind.as_ref() {
        // Le pilote décrit ici tout son réseau, sur plusieurs lignes.
        return DbErr::Custom("aucun serveur ne répond".to_owned());
    }
    DbErr::Custom(cause.kind.to_string())
}

/// Traduit une erreur de base sans révéler de détail interne à l'appelant.
///
/// Une valeur déjà prise est signalée sur son champ.
#[must_use]
pub fn error(cause: &mongodb::error::Error) -> Error {
    if let Some(message) = duplicate(cause) {
        let mut error = Error::new(ErrorKind::Conflict, "cette valeur existe déjà");
        let field = index(message).and_then(|name| name.strip_prefix(UNIQUE));
        let fields = field.map(|field| (field.to_owned(), error.message.clone()));
        error.fields = fields.into_iter().collect();
        return error;
    }
    tracing::error!("base de données : {cause}");
    Error::new(
        ErrorKind::Unavailable,
        "la base de données est momentanément indisponible",
    )
}

/// Message d'un doublon. Il arrive par deux chemins, selon l'opération.
fn duplicate(cause: &mongodb::error::Error) -> Option<&str> {
    match cause.kind.as_ref() {
        Cause::Write(WriteFailure::WriteError(error)) if error.code == DUPLICATE => {
            Some(&error.message)
        }
        Cause::Command(error) if error.code == DUPLICATE => Some(&error.message),
        _ => None,
    }
}

/// Nom de l'index, toujours avant la valeur : celle-ci ne peut donc pas désigner un autre champ.
fn index(message: &str) -> Option<&str> {
    let (_, rest) = message.split_once(" index: ")?;
    rest.split(' ').next()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn lit_l_index_et_jamais_la_valeur() {
        let message = "E11000 duplicate key error collection: fw.annuaire_membres index: unique_courriel dup key: { courriel: \" index: unique_nom \" }";
        assert_eq!(index(message), Some("unique_courriel"));
        assert_eq!(index("autre message"), None);
    }

    #[tokio::test]
    async fn une_adresse_refusee_ne_montre_pas_son_mot_de_passe() {
        for url in [
            "mongodb://fw:tres-secret@127.0.0.1",
            "mongodb://fw:tres-secret@/fw",
            "mongodb://fw:tres-secret@127.0.0.1:port/fw",
        ] {
            let error = client(url, "FW_ESSAI_DATABASE_URL").await.unwrap_err();
            let text = format!("{error} {error:?}");
            assert!(text.contains("FW_ESSAI_DATABASE_URL"), "{text}");
            assert!(!text.contains("tres-secret"), "{text}");
        }
    }

    #[tokio::test]
    async fn une_description_ne_joint_aucune_base() {
        let database = client(UNUSED_URL, "essai").await.unwrap();
        assert_eq!(database.name(), "description");
    }
}
