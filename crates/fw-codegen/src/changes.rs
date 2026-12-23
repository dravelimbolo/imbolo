//! Comparaison entre l'état voulu et le projet.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use crate::ledger::{self, Ledger};
use crate::{CodegenError, LEDGER_PATH};

/// Opération prévue sur un fichier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Le fichier n'existe pas encore.
    Create,
    /// Le fichier généré change de contenu.
    Update,
    /// Le fichier généré ne sert plus.
    Delete,
}

impl fmt::Display for Action {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.pad(match self {
            Self::Create => "créer",
            Self::Update => "modifier",
            Self::Delete => "supprimer",
        })
    }
}

/// Raison d'un refus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictReason {
    /// Le fichier n'a pas été écrit par l'outil.
    Manual,
    /// Le fichier généré a été modifié ensuite.
    Edited,
}

/// Fichier que l'outil refuse de remplacer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    /// Chemin relatif à la racine.
    pub path: PathBuf,
    /// Raison du refus.
    pub reason: ConflictReason,
}

impl fmt::Display for Conflict {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reason = match self.reason {
            ConflictReason::Manual => "fichier écrit à la main",
            ConflictReason::Edited => "fichier généré puis modifié à la main",
        };
        write!(formatter, "{} : {reason}", self.path.display())
    }
}

/// Modifications calculées, pas encore écrites.
#[derive(Debug)]
pub struct Changes {
    ledger: Ledger,
    desired: BTreeMap<PathBuf, String>,
    actions: BTreeMap<PathBuf, Action>,
}

impl Changes {
    /// Compare l'ensemble complet des fichiers voulus au projet, sans rien écrire.
    ///
    /// Un fichier du registre absent de `desired` sera supprimé.
    ///
    /// # Errors
    ///
    /// Renvoie tous les conflits d'un coup, ou une erreur de lecture.
    pub fn compute(root: &Path, desired: BTreeMap<PathBuf, String>) -> Result<Self, CodegenError> {
        let ledger = Ledger::load(root)?;
        if desired.contains_key(Path::new(LEDGER_PATH)) {
            return Err(CodegenError::UnsafePath(LEDGER_PATH.into()));
        }
        let mut actions = BTreeMap::new();
        let mut conflicts = Vec::new();
        let obsolete = ledger.paths().filter(|path| !desired.contains_key(*path));
        for path in desired.keys().chain(obsolete) {
            let current = ledger::read(root, path)?;
            match decide(ledger.hash_of(path), current.as_deref(), desired.get(path)) {
                Ok(action) => actions.extend(action.map(|action| (path.clone(), action))),
                Err(reason) => conflicts.push(Conflict {
                    path: path.clone(),
                    reason,
                }),
            }
        }
        if conflicts.is_empty() {
            Ok(Self {
                ledger,
                desired,
                actions,
            })
        } else {
            Err(CodegenError::Conflicts(conflicts))
        }
    }

    /// Opérations prévues, triées par chemin.
    #[must_use]
    pub fn actions(&self) -> &BTreeMap<PathBuf, Action> {
        &self.actions
    }

    /// Écrit les fichiers puis le registre.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si une écriture échoue. Les fichiers déjà écrits le
    /// restent : l'appelant travaille sur une branche Git dédiée.
    pub fn apply(mut self, root: &Path) -> Result<(), CodegenError> {
        for (path, action) in &self.actions {
            match self.desired.get(path) {
                Some(content) if *action != Action::Delete => {
                    ledger::write(root, path, content.as_bytes())?;
                }
                _ => ledger::remove(root, path)?,
            }
        }
        let before = self.ledger.clone();
        let obsolete: Vec<_> = before
            .paths()
            .filter(|path| !self.desired.contains_key(*path))
            .collect();
        for path in obsolete {
            self.ledger.forget(path);
        }
        for (path, content) in self.desired {
            self.ledger.record(path, content.as_bytes());
        }
        if self.ledger == before {
            Ok(())
        } else {
            self.ledger.save(root)
        }
    }
}

fn decide(
    recorded: Option<&str>,
    current: Option<&[u8]>,
    desired: Option<&String>,
) -> Result<Option<Action>, ConflictReason> {
    let Some(current) = current else {
        return Ok(desired.map(|_| Action::Create));
    };
    match recorded {
        None => return Err(ConflictReason::Manual),
        Some(hash) if hash != ledger::hash(current) => return Err(ConflictReason::Edited),
        Some(_) => {}
    }
    Ok(match desired {
        None => Some(Action::Delete),
        Some(content) if content.as_bytes() != current => Some(Action::Update),
        Some(_) => None,
    })
}
