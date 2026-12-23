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
