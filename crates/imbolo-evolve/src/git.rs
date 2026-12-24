//! Opérations Git, toujours sans perte pour le développeur.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::EvolveError;
use crate::error::tail;

/// Dépôt dont la racine est celle du projet.
pub(crate) struct Repository {
    root: PathBuf,
}

impl Repository {
    pub fn open(root: &Path) -> Result<Self, EvolveError> {
        let refused = || EvolveError::NotRepositoryRoot(root.to_owned());
        let root = root.canonicalize().map_err(|_| refused())?;
        let top = git(&root, &["rev-parse", "--show-toplevel"]).map_err(|_| refused())?;
        git(&root, &["rev-parse", "--verify", "HEAD"]).map_err(|_| refused())?;
        if Path::new(top.trim_end()).canonicalize().ok().as_ref() == Some(&root) {
            Ok(Self { root })
        } else {
            Err(refused())
        }
    }

    pub fn ensure_clean(&self) -> Result<(), EvolveError> {
        let status = git(&self.root, &["status", "--porcelain"])?;
        if status.is_empty() {
            Ok(())
        } else {
            Err(EvolveError::Dirty(tail(&status)))
        }
    }

    pub fn has_branch(&self, name: &str) -> bool {
        let reference = format!("refs/heads/{name}");
        git(&self.root, &["show-ref", "--verify", "--quiet", &reference]).is_ok()
    }

    pub fn create_branch(&self, name: &str, commit: &str) -> Result<(), EvolveError> {
        git(&self.root, &["branch", name, commit]).map(drop)
    }

    /// Avance la branche courante, seulement si rien ne peut être perdu.
    pub fn fast_forward(&self, commit: &str) -> Result<(), EvolveError> {
        git(&self.root, &["merge", "--quiet", "--ff-only", commit]).map(drop)
    }

    /// Commits du plus récent au plus ancien, avec la valeur de deux lignes finales.
    pub fn trailers(&self, first: &str, second: &str) -> Result<Vec<[String; 3]>, EvolveError> {
        let field = |key| format!("%(trailers:key={key},valueonly,separator=%x2C)");
        let format = format!("--format=%H%x09{}%x09{}", field(first), field(second));
        let log = git(&self.root, &["log", &format])?;
        let commits = log.lines().filter_map(|line| {
            let mut fields = line.splitn(3, '\t').map(ToOwned::to_owned);
            Some([fields.next()?, fields.next()?, fields.next()?])
        });
        Ok(commits.collect())
    }

    /// Crée un espace de travail détaché, à l'état du dernier commit.
    pub fn worktree(&self) -> Result<Worktree, EvolveError> {
        let common = git(
            &self.root,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        )?;
        let path = Path::new(common.trim_end()).join("fw-evolution");
        if path.exists() {
            return Err(EvolveError::Busy(path));
        }
        let text = path.to_string_lossy();
        git(
            &self.root,
            &["worktree", "add", "--quiet", "--detach", &text, "HEAD"],
        )?;
        Ok(Worktree {
            repository: self.root.clone(),
            path,
        })
    }
}

/// Espace de travail temporaire, retiré à la fin.
pub(crate) struct Worktree {
    repository: PathBuf,
    path: PathBuf,
}

impl Worktree {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Fichiers différents du dernier commit.
    pub fn changed_files(&self) -> Result<Vec<PathBuf>, EvolveError> {
        git(&self.path, &["add", "--all"])?;
        let names = git(
            &self.path,
            &["diff", "--cached", "--name-only", "--no-renames", "-z"],
        )?;
        Ok(names.split_terminator('\0').map(PathBuf::from).collect())
    }

    /// Annule un commit sans l'enregistrer. Rend les fichiers en conflit.
    pub fn revert(&self, commit: &str) -> Result<Vec<String>, EvolveError> {
        let outcome = git(&self.path, &["revert", "--no-commit", commit]);
        let conflicts = git(
            &self.path,
            &["diff", "--name-only", "--diff-filter=U", "-z"],
        )?;
        let conflicts: Vec<_> = conflicts
            .split_terminator('\0')
            .map(ToOwned::to_owned)
            .collect();
        if conflicts.is_empty() {
            outcome?;
        }
        Ok(conflicts)
    }

    /// Reprend la version du dernier commit.
    pub fn restore(&self, file: &str) -> Result<(), EvolveError> {
        git(&self.path, &["checkout", "--quiet", "HEAD", "--", file]).map(drop)
    }

    /// Enregistre tout et rend l'identifiant du commit.
    pub fn commit(&self, message: &str) -> Result<String, EvolveError> {
        git(&self.path, &["add", "--all"])?;
        git(&self.path, &["commit", "--quiet", "--message", message])?;
        Ok(git(&self.path, &["rev-parse", "HEAD"])?
            .trim_end()
            .to_owned())
    }
}

impl Drop for Worktree {
    fn drop(&mut self) {
        let path = self.path.to_string_lossy();
        if let Err(error) = git(&self.repository, &["worktree", "remove", "--force", &path]) {
            eprintln!("espace de travail non retiré : {error}");
        }
    }
}

fn git(directory: &Path, arguments: &[&str]) -> Result<String, EvolveError> {
    let mut command = Command::new("git");
    // Ces variables, présentes dans un hook, viseraient un autre dépôt.
    for variable in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
        command.env_remove(variable);
    }
    let output = command.current_dir(directory).args(arguments).output();
    let output = output.map_err(EvolveError::io("git"))?;
    require_success(&format!("git {}", arguments.join(" ")), &output)?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub(crate) fn require_success(command: &str, output: &Output) -> Result<(), EvolveError> {
    if output.status.success() {
        return Ok(());
    }
    let text = [&output.stdout[..], &output.stderr[..]].concat();
    let output = tail(&String::from_utf8_lossy(&text));
    Err(EvolveError::Command {
        command: command.to_owned(),
        output,
    })
}
