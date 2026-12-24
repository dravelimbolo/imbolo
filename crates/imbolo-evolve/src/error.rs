//! Échecs d'une évolution.

use std::path::PathBuf;

use crate::PlanError;

/// Raison de l'arrêt. Le dossier du développeur n'a pas été modifié.
#[derive(Debug, thiserror::Error)]
pub enum EvolveError {
    /// Dossier qui n'est pas la racine d'un dépôt Git.
    #[error("{} doit être la racine d'un dépôt Git avec au moins un commit", .0.display())]
    NotRepositoryRoot(PathBuf),
    /// Travail non enregistré.
    #[error("des modifications ne sont pas enregistrées, faire un commit d'abord :\n{0}")]
    Dirty(String),
    /// Espace de travail laissé par une exécution en cours ou interrompue.
    #[error(
        "une évolution est en cours ou a été interrompue ; si aucune ne tourne, lancer :\n  git worktree remove --force \"{}\"", .0.display()
    )]
    Busy(PathBuf),
    /// Branche déjà présente.
    #[error("la branche {0} existe déjà, la fusionner ou la supprimer d'abord")]
    BranchExists(String),
    /// Transactions sans décision.
    #[error("décision attendue pour : {}. Voir les choix avec --plan", .0.join(", "))]
    Undecided(Vec<String>),
    /// Contrôle en échec avant la transformation.
    #[error("le projet doit être au vert avant d'évoluer\n{0}")]
    FailedBefore(Box<EvolveError>),
    /// Contrôle en échec après la transformation.
    #[error("transformation abandonnée, le projet reste dans son état initial\n{0}")]
    FailedAfter(Box<EvolveError>),
    /// Fichiers modifiés sans avoir été annoncés.
    #[error("fichiers modifiés de façon imprévue : {}", .0.join(", "))]
    UnexpectedChanges(Vec<String>),
    /// Aucune évolution à annuler dans l'historique courant.
    #[error(
        "aucune évolution à annuler sur cette branche. Une évolution non fusionnée s'abandonne en supprimant sa branche"
    )]
    NothingToRollBack,
    /// Le travail ajouté depuis touche les mêmes lignes.
    #[error(
        "retour arrière impossible sans perdre du travail ajouté depuis l'évolution. Fichiers concernés :\n  {}\nAucun changement effectué", .0.join("\n  ")
    )]
    RollbackConflict(Vec<String>),
    /// Commande externe en échec.
    #[error("échec de : {command}\n{output}")]
    Command {
        /// Commande lancée.
        command: String,
        /// Fin de sa sortie.
        output: String,
    },
    /// Processus qui ne répond pas.
    #[error("le processus {name} n'a pas démarré\n{log}")]
    NotReady {
        /// Nom du processus.
        name: String,
        /// Fin de son journal.
        log: String,
    },
    /// Plan impossible.
    #[error(transparent)]
    Plan(#[from] PlanError),
    /// Erreur du système.
    #[error("{context} : {source}")]
    Io {
        /// Opération tentée.
        context: String,
        /// Cause système.
        source: std::io::Error,
    },
}

impl EvolveError {
    pub(crate) fn io(context: impl Into<String>) -> impl FnOnce(std::io::Error) -> Self {
        let context = context.into();
        move |source| Self::Io { context, source }
    }
}

/// Garde la fin d'un texte, où se trouve en général la cause.
pub(crate) fn tail(text: &str) -> String {
    const LINES: usize = 40;
    let lines: Vec<_> = text.trim_end().lines().collect();
    lines[lines.len().saturating_sub(LINES)..].join("\n")
}
