//! Copie jetable de l'application témoin, jamais transformée sur place.

#![allow(clippy::unwrap_used, dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use fw_evolve::Request;
use fw_manifest::{Manifest, TransactionStrategy};
use tempfile::TempDir;

pub struct Project {
    pub directory: TempDir,
}

impl Project {
    pub fn new() -> Self {
        let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let directory = tempfile::tempdir().unwrap();
        copy(&repository.join("examples/boutique"), directory.path());
        let project = Self { directory };
        let runtime = repository.join("crates/fw-runtime").display().to_string();
        project.edit("Cargo.toml", "../../crates/fw-runtime", &runtime);
        // L'image contient les sources du framework : son fichier suit ce chemin.
        let files = fw_codegen::generate(project.root(), &project.manifest()).unwrap();
        let changes = fw_codegen::Changes::compute(project.root(), files).unwrap();
        changes.apply(project.root()).unwrap();
        project
    }

    pub fn root(&self) -> &Path {
        self.directory.path()
    }

    pub fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root().join(path)).unwrap()
    }

    pub fn edit(&self, path: &str, from: &str, to: &str) {
        let text = self.read(path);
        assert!(text.contains(from), "{path} ne contient pas {from}");
        fs::write(self.root().join(path), text.replace(from, to)).unwrap();
    }

    pub fn manifest(&self) -> Manifest {
        Manifest::parse(&self.read("fw.toml")).unwrap()
    }

    /// Contenu de tous les fichiers, hors Git et compilation.
    pub fn snapshot(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut files = BTreeMap::new();
        visit(self.root(), &mut |path| {
            files.insert(path.to_owned(), fs::read(path).unwrap());
        });
        files
    }
}

pub fn request(module: &str, transactions: &[&str]) -> Request {
    let decisions = transactions
        .iter()
        .map(|name| ((*name).to_owned(), TransactionStrategy::Saga))
        .collect();
    Request {
        module: module.to_owned(),
        decisions,
    }
}

fn visit(directory: &Path, action: &mut dyn FnMut(&Path)) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let ignored = path
            .file_name()
            .is_some_and(|name| name == "target" || name == ".git");
        if path.is_dir() && !ignored {
            visit(&path, action);
        } else if path.is_file() {
            action(&path);
        }
    }
}

fn copy(from: &Path, to: &Path) {
    visit(from, &mut |path| {
        let target = to.join(path.strip_prefix(from).unwrap());
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(path, target).unwrap();
    });
}

/// Compilation partagée par les tests, hors des projets temporaires.
const TARGET: &str = concat!(env!("CARGO_TARGET_TMPDIR"), "/evolution");

/// Réserve la compilation partagée, y compris entre deux exécutables de test.
pub struct Build {
    _lock: fs::File,
}

impl Build {
    pub fn reserve(project: &Project) -> Self {
        fs::create_dir_all(TARGET).unwrap();
        let lock =
            fs::File::create(concat!(env!("CARGO_TARGET_TMPDIR"), "/evolution.lock")).unwrap();
        lock.lock().unwrap();
        let link = project.root().join("target");
        if !link.exists() {
            std::os::unix::fs::symlink(TARGET, link).unwrap();
            fs::write(project.root().join(".git/info/exclude"), "/target\n").unwrap();
        }
        Self { _lock: lock }
    }

    /// Compile et teste le dossier du projet lui-même.
    pub fn verify(&self, project: &Project) {
        // Des dates récentes interdisent à Cargo de reprendre une autre copie.
        visit(project.root(), &mut |path| {
            let file = fs::File::options().append(true).open(path).unwrap();
            file.set_modified(std::time::SystemTime::now()).unwrap();
        });
        fw_evolve::verify(project.root(), &project.manifest(), &self.target()).unwrap();
    }

    pub fn target(&self) -> PathBuf {
        Path::new(TARGET).join("fw-evolution")
    }
}

impl Project {
    /// Projet dans son propre dépôt, avec une identité locale de test.
    pub fn with_git() -> Self {
        let project = Self::new();
        project.git(&["init", "--quiet", "--initial-branch", "main"]);
        for (key, value) in [
            ("user.name", "Test"),
            ("user.email", "test@example.invalid"),
            ("commit.gpgsign", "false"),
            ("core.hooksPath", "/dev/null"),
        ] {
            project.git(&["config", key, value]);
        }
        project.commit("initial");
        project
    }

    pub fn git(&self, arguments: &[&str]) -> String {
        let output = std::process::Command::new("git")
            .args(arguments)
            .current_dir(self.root())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }

    pub fn commit(&self, message: &str) {
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--message", message]);
    }

    /// Prouve qu'un échec n'a laissé ni branche, ni espace de travail, ni modification.
    pub fn assert_untouched(&self) {
        assert_eq!(self.git(&["status", "--porcelain"]), "");
        assert_eq!(
            self.git(&["branch", "--format", "%(refname:short)"]),
            "main\n"
        );
        assert_eq!(self.git(&["worktree", "list"]).lines().count(), 1);
    }
}
