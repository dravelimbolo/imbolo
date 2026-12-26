//! Image et démarrage en production, déduits de la répartition des processus.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Component, Path, PathBuf};

use imbolo_manifest::{Database, Manifest};
use toml_edit::DocumentMut;

use crate::topology::{
    APPLICATION, Process, internal_url_variable, processes, public_url_variable,
};
use crate::{CodegenError, certificates, client, module};

/// Dossier de la clé qui signe les certificats, vu par un seul programme.
const AUTHORITY: &str = "autorite";
const DIRECTORY: &str = "deploiement";
const HEADER: &str = "# Fichier généré par fw, ne pas modifier.\n";

/// Produit l'image, le démarrage de tous les processus et l'exemple de réglages.
pub(crate) fn generate(
    root: &Path,
    manifest: &Manifest,
    files: &mut BTreeMap<PathBuf, String>,
) -> Result<(), CodegenError> {
    let project = Project {
        manifest,
        name: application_name(root)?,
        framework: Framework::find(root)?,
        processes: processes(manifest),
        migrates: !module::with_migrations(root, manifest)?.is_empty(),
    };
    let directory = Path::new(DIRECTORY);
    files.insert(directory.join("Dockerfile"), project.dockerfile());
    let ignored = include_str!("../templates/dockerignore.txt");
    files.insert(
        directory.join("Dockerfile.dockerignore"),
        format!("{HEADER}{ignored}"),
    );
    files.insert(directory.join("compose.yaml"), project.compose());
    files.insert(directory.join(".env.example"), project.settings());
    Ok(())
}

/// Nom du paquet qui démarre l'application principale.
///
/// # Errors
///
/// Renvoie une erreur si `app/Cargo.toml` est illisible ou sans nom.
pub fn application_name(root: &Path) -> Result<String, CodegenError> {
    let path = root.join("app/Cargo.toml");
    let document = read(&path)?;
    let name = document.get("package").and_then(|item| item.get("name"));
    let name = name.and_then(|item| item.as_str());
    name.map(ToOwned::to_owned)
        .ok_or_else(|| CodegenError::Unsupported {
            path,
            message: "package.name est absent".to_owned(),
        })
}

pub(crate) fn read(path: &Path) -> Result<DocumentMut, CodegenError> {
    let text = fs::read_to_string(path).map_err(|source| CodegenError::Io {
        path: path.to_owned(),
        source,
    })?;
    text.parse().map_err(|error| CodegenError::Unsupported {
        path: path.to_owned(),
        message: format!("{error}"),
    })
}

/// Sources locales du framework, à placer dans l'image au même endroit relatif.
struct Framework {
    /// Dossier donné à Docker, relatif au projet ou absolu.
    source: PathBuf,
    /// Emplacement dans l'image.
    destination: PathBuf,
    /// Emplacement du projet dans l'image.
    project: PathBuf,
}

impl Framework {
    /// Rend `None` quand le framework est publié : cargo le télécharge.
    fn find(root: &Path) -> Result<Option<Self>, CodegenError> {
        let document = read(&root.join("Cargo.toml"))?;
        let path = document.get("workspace").and_then(|item| {
            let runtime = item.get("dependencies")?.get("imbolo-runtime")?;
            runtime.get("path")?.as_str()
        });
        // Les crates sont dans `<framework>/crates/<nom>`.
        let source = path.and_then(|path| Path::new(path).parent()?.parent());
        Ok(source.map(Self::at))
    }

    /// Garde le même chemin relatif entre le projet et le framework.
    fn at(source: &Path) -> Self {
        let parents = source.components();
        let parents = parents.filter(|part| *part == Component::ParentDir).count();
        let mut project = PathBuf::from("/depot");
        project.extend(std::iter::repeat_n("n", parents.saturating_sub(1)));
        project.push("projet");
        let mut destination = project.clone();
        for part in source.components() {
            match part {
                Component::ParentDir => {
                    destination.pop();
                }
                Component::CurDir => {}
                other => destination.push(other),
            }
        }
        Self {
            source: source.to_owned(),
            destination,
            project,
        }
    }
}

struct Project<'a> {
    manifest: &'a Manifest,
    name: String,
    framework: Option<Framework>,
    processes: Vec<Process>,
    migrates: bool,
}

impl Project<'_> {
    fn dockerfile(&self) -> String {
        let mut packages = vec![self.name.clone()];
        let services = self.processes.iter().filter_map(|p| p.service.as_ref());
        packages.extend(services.map(|name| format!("{name}-service")));
        if self.migrates {
            packages.push("migrate".to_owned());
        }
        let mut certificates = String::new();
        if self.is_split() {
            packages.push(certificates::PACKAGE.to_owned());
            certificates = self
                .certificate_names()
                .map(|name| format!(" /tls/{name}"))
                .collect();
        }
        let selected: String = packages.iter().map(|name| format!(" -p {name}")).collect();
        let binaries: String = packages
            .iter()
            .map(|name| format!(" target/release/{name}"))
            .collect();
        let (copy, directory) = match &self.framework {
            Some(framework) => (
                format!(
                    "COPY --from=framework / {}/\n",
                    framework.destination.display()
                ),
                framework.project.display().to_string(),
            ),
            None => (String::new(), "/depot/projet".to_owned()),
        };
        let (stage, client_copy) = if self.manifest.client().is_some() {
            (client::docker_stage(&directory), client::DOCKER_COPY)
        } else {
            (String::new(), "")
        };
        let template = include_str!("../templates/Dockerfile.txt");
        let text = template
            .replace("{{client_stage}}", &stage)
            .replace("{{client_copy}}", client_copy)
            .replace("{{framework}}", &copy)
            .replace("{{directory}}", &directory)
            .replace("{{selected}}", &selected)
            .replace("{{binaries}}", &binaries)
            .replace("{{certificates}}", &certificates)
            .replace("{{name}}", &self.name);
        // La directive `syntax` doit rester la première ligne.
        text.replacen('\n', &format!("\n{HEADER}"), 1)
    }

    /// Indique si plusieurs processus échangent.
    fn is_split(&self) -> bool {
        self.processes.len() > 1
    }

    /// Programme qui crée les certificats, et le volume de chacun.
    ///
    /// Seul ce programme voit la clé de l'autorité et celles de tous les processus.
    fn certificates(&self) -> String {
        let mut text = format!(
            "\n  certificats:\n    <<: *processus\n    env_file: []\n    command: [{:?}]\n    restart: \"no\"\n    healthcheck: {{ disable: true }}\n    network_mode: none\n    environment:\n      FW_TLS_DIRECTORY: /tls\n    volumes:\n",
            certificates::PACKAGE
        );
        for name in self.certificate_names() {
            let _ = writeln!(text, "      - tls_{name}:/tls/{name}");
        }
        text
    }

    fn certificate_names(&self) -> impl Iterator<Item = &str> {
        std::iter::once(AUTHORITY).chain(self.processes.iter().map(Process::name))
    }

    fn uses(&self, database: Database) -> bool {
        let mut modules = self.manifest.modules().values();
        modules.any(|module| module.database == Some(database))
    }

    fn compose(&self) -> String {
        let contexts = self.framework.as_ref().map_or_else(String::new, |found| {
            // Un chemin relatif part de ce dossier, un cran sous la racine du projet.
            let source = Path::new("..").join(&found.source);
            format!(
                "    additional_contexts:\n      framework: {:?}\n",
                source.to_string_lossy()
            )
        });
        let mut text = include_str!("../templates/compose.yaml.txt")
            .replace("{{contexts}}", &contexts)
            .replace("{{name}}", &self.name);
        if self.migrates {
            text += "\n  migrations:\n    <<: *processus\n    env_file: []\n    command: [\"migrate\", \"up\"]\n    restart: \"no\"\n    healthcheck: { disable: true }\n    networks: [interne, donnees]\n";
            text += &self.waits_for_servers();
            text += "    environment:\n";
            text += &self.databases(self.manifest.modules().keys());
            text += "      FW_DATA_DIR: /donnees\n";
        }
        if self.is_split() {
            text += &self.certificates();
        }
        for process in &self.processes {
            text += &self.process(process);
        }
        if self.uses(Database::Postgres) {
            text += include_str!("../templates/postgres.yaml.txt");
        }
        if self.uses(Database::Mysql) {
            text += include_str!("../templates/mysql.yaml.txt");
        }
        if self.uses(Database::Mongodb) {
            text += include_str!("../templates/mongodb.yaml.txt");
        }
        text += include_str!("../templates/networks.yaml.txt");
        if self.uses(Database::Postgres) {
            text += "  postgres:\n";
        }
        if self.uses(Database::Mysql) {
            text += "  mysql:\n";
        }
        if self.uses(Database::Mongodb) {
            text += "  mongodb:\n";
        }
        if self.is_split() {
            for name in self.certificate_names() {
                let _ = writeln!(text, "  tls_{name}:");
            }
        }
        text
    }

    fn waits_for_servers(&self) -> String {
        let servers = [
            (Database::Postgres, "postgres"),
            (Database::Mysql, "mysql"),
            (Database::Mongodb, "mongodb"),
        ];
        let mut text = String::new();
        for (_, name) in servers.iter().filter(|(kind, _)| self.uses(*kind)) {
            let _ = writeln!(text, "      {name}: {{ condition: service_healthy }}");
        }
        if text.is_empty() {
            text
        } else {
            format!("    depends_on:\n{text}")
        }
    }

    fn process(&self, process: &Process) -> String {
        let (name, command, networks) = match &process.service {
            Some(module) => (
                module.as_str(),
                format!("{module}-service"),
                "interne, donnees",
            ),
            None => (APPLICATION, self.name.clone(), "frontal, interne, donnees"),
        };
        let mut text = format!(
            "\n  {name}:\n    <<: *processus\n    command: [{command:?}]\n    networks: [{networks}]\n"
        );
        if self.is_split() {
            let _ = writeln!(
                text,
                "    volumes: [\"donnees:/donnees\", \"tls_{name}:/tls/{name}:ro\"]"
            );
        }
        if self.migrates || self.is_split() {
            text += "    depends_on:\n";
        }
        if self.migrates {
            text += "      migrations: { condition: service_completed_successfully }\n";
        }
        if self.is_split() {
            text += "      certificats: { condition: service_completed_successfully }\n";
        }
        text += "    environment:\n      <<: *reglages\n";
        if self.is_split() {
            // Même chemin que dans `certificats` : Docker reprend les droits du dossier de l'image.
            let _ = writeln!(text, "      FW_TLS_DIRECTORY: /tls/{name}");
        }
        if process.service.is_some() {
            text += "      FW_HEALTH_ADDRESS: 127.0.0.1:3001\n";
        }
        if process.service.is_none() {
            text += "      FW_TRUSTED_PROXIES: ${FW_PROXY_ADDRESS:-172.30.250.6}\n";
        }
        text += &self.databases(process.modules.iter());
        for other in &self.processes {
            let host = other.name();
            if let (None, Some(module)) = (&process.service, &other.service) {
                let variable = public_url_variable(module);
                let _ = writeln!(text, "      {variable}: https://{host}:3000");
            }
            for module in process.reached(self.manifest) {
                if other.modules.contains(&module) {
                    let variable = internal_url_variable(&module);
                    let _ = writeln!(text, "      {variable}: https://{host}:3100");
                }
            }
        }
        text
    }

    /// Adresse de la base de chaque module, remplaçable par une base externe.
    fn databases<'m>(&self, modules: impl Iterator<Item = &'m String>) -> String {
        let mut text = String::new();
        for name in modules {
            let default = match self.manifest.modules()[name].database {
                Some(Database::Postgres) => {
                    "postgres://fw:${FW_DATABASE_PASSWORD}@postgres:5432/fw"
                }
                Some(Database::Mysql) => "mysql://fw:${FW_DATABASE_PASSWORD}@mysql:3306/fw",
                Some(Database::Mongodb) => {
                    "mongodb://fw:${FW_DATABASE_PASSWORD}@mongodb:27017/fw?authSource=admin"
                }
                Some(Database::Sqlite) | None => continue,
            };
            let variable = crate::database_url_variable(name);
            let _ = writeln!(text, "      {variable}: ${{{variable}:-{default}}}");
        }
        text
    }

    fn settings(&self) -> String {
        let mut text = format!("{HEADER}{}", include_str!("../templates/env.txt"));
        let has_server = [Database::Postgres, Database::Mysql, Database::Mongodb];
        if has_server.into_iter().any(|database| self.uses(database)) {
            text += "# Mot de passe de la base, sans caractère spécial : openssl rand -hex 32\nFW_DATABASE_PASSWORD=\n";
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn garde_le_meme_chemin_relatif_dans_l_image() {
        for (source, project, destination) in [
            ("/home/x/fw", "/depot/projet", "/home/x/fw"),
            ("../fw", "/depot/projet", "/depot/fw"),
            ("../..", "/depot/n/projet", "/depot"),
        ] {
            let found = Framework::at(Path::new(source));
            assert_eq!(found.project, Path::new(project), "{source}");
            assert_eq!(found.destination, Path::new(destination), "{source}");
        }
    }
}
