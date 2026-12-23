//! Connexion propre à chaque module.

use std::env;

use sea_orm::{ConnectOptions, Database, DatabaseConnection, DbErr};

use crate::migration::Migrator;

/// Base inaccessible. L'adresse, qui contient un mot de passe, n'est jamais citée.
#[derive(Debug, thiserror::Error)]
pub enum DataError {
    /// Adresse absente.
    #[error("la variable {0} est obligatoire, avec l'adresse de la base")]
    MissingUrl(String),
    /// Adresse d'une autre base que celle du manifeste.
    #[error("{0} ne correspond pas à la base déclarée dans fw.toml")]
    WrongKind(String),
    /// Migration automatique en échec.
    #[error("migration du module {module} : {source}")]
    Migration {
        /// Module concerné.
        module: String,
        /// Cause donnée par la base.
        source: DbErr,
    },
    /// Connexion refusée.
    #[error("connexion impossible avec {variable} : {source}")]
    Connection {
        /// Variable qui contient l'adresse.
        variable: String,
        /// Cause donnée par le pilote.
        source: DbErr,
    },
}

impl From<DataError> for std::io::Error {
    fn from(error: DataError) -> Self {
        Self::other(error)
    }
}

/// Variable qui contient l'adresse de la base d'un module.
#[must_use]
pub fn url_variable(module: &str) -> String {
    format!("FW_{}_DATABASE_URL", module.to_uppercase())
}

/// Dossier des bases SQLite locales, le dossier courant par défaut.
pub const DIRECTORY_VARIABLE: &str = "FW_DATA_DIR";
/// Applique les migrations à l'ouverture. Réservé aux tests et au développement.
pub const AUTO_MIGRATE_VARIABLE: &str = "FW_AUTO_MIGRATE";

/// Base déclarée dans `fw.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Fichier local, utilisable sans configuration.
    Sqlite,
    /// Serveur PostgreSQL.
    Postgres,
    /// Serveur MySQL.
    Mysql,
}

impl Kind {
    fn accepts(self, url: &str) -> bool {
        let schemes: &[&str] = match self {
            Self::Sqlite => &["sqlite:"],
            Self::Postgres => &["postgres:", "postgresql:"],
            Self::Mysql => &["mysql:"],
        };
        schemes.iter().any(|scheme| url.starts_with(scheme))
    }
}

/// Adresse configurée, ou fichier local pour SQLite.
fn url(module: &str, kind: Kind) -> Result<String, DataError> {
    let variable = url_variable(module);
    match env::var(&variable) {
        Ok(url) if kind.accepts(&url) => Ok(url),
        Ok(_) => Err(DataError::WrongKind(variable)),
        Err(_) if kind == Kind::Sqlite => {
            let directory = env::var(DIRECTORY_VARIABLE).unwrap_or_else(|_| ".".to_owned());
            Ok(format!("sqlite://{directory}/{module}.sqlite?mode=rwc"))
        }
        Err(_) => Err(DataError::MissingUrl(variable)),
    }
}

/// Ouvre la base d'un module.
///
/// # Errors
///
/// Renvoie une erreur si l'adresse est absente ou inadaptée, ou si la base ne répond pas.
pub async fn connect(module: &str, kind: Kind) -> Result<DatabaseConnection, DataError> {
    let mut options = ConnectOptions::new(url(module, kind)?);
    // Les requêtes journalisées pourraient contenir des données personnelles.
    options.sqlx_logging(false);
    let connection = Database::connect(options).await;
    connection.map_err(|source| DataError::Connection {
        variable: url_variable(module),
        source,
    })
}

/// Ouvre la base d'un module et applique ses migrations si l'environnement le demande.
///
/// # Errors
///
/// Renvoie une erreur si la base est inaccessible ou si une migration échoue.
pub async fn open(migrator: &Migrator) -> Result<DatabaseConnection, DataError> {
    let database = connect(migrator.module(), migrator.kind()).await?;
    if env::var(AUTO_MIGRATE_VARIABLE).is_ok_and(|value| value == "1") {
        let applied = migrator.apply(&database).await;
        applied.map_err(|source| DataError::Migration {
            module: migrator.module().to_owned(),
            source,
        })?;
    }
    Ok(database)
}
