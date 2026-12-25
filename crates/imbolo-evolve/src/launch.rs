//! Lancement local de tous les processus d'un projet compilé.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use imbolo_codegen::{
    Process, application_name, internal_url_variable, processes, public_url_variable,
};
use imbolo_manifest::Manifest;
use tempfile::TempDir;
use uuid::Uuid;

use crate::error::tail;
use crate::{EvolveError, PlanError};

const START_TIMEOUT: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(25);

/// Contexte d'un lancement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// Port libre et bases neuves, supprimées à la fin.
    Test,
    /// Comme pour un test, sans joindre aucune base : seule la description des URL est lue.
    Description,
    /// Adresse fixe, bases conservées et journaux affichés.
    Development {
        /// Adresse de l'application principale.
        address: SocketAddr,
    },
}

/// Compte tiré au hasard à chaque lancement de tests.
#[derive(Clone)]
pub struct Administrator {
    /// Adresse du compte.
    pub email: String,
    /// Mot de passe du compte.
    pub password: String,
}

impl Administrator {
    fn random() -> Self {
        Self {
            email: format!("admin-{}@exemple.test", Uuid::new_v4().simple()),
            password: Uuid::new_v4().to_string(),
        }
    }

    pub(crate) fn environment(&self) -> [(&'static str, &str); 2] {
        [
            ("FW_ADMIN_EMAIL", &self.email),
            ("FW_ADMIN_PASSWORD", &self.password),
        ]
    }
}

/// Processus en marche, arrêtés à la fin.
pub struct Running {
    /// Adresse de l'application principale.
    pub base_url: String,
    /// Administrateur créé pour les tests. Aucun compte connu d'avance n'existe.
    pub administrator: Option<Administrator>,
    processes: Vec<RunningProcess>,
    certificates: Option<TempDir>,
    /// Supprimé après l'arrêt des processus, déclarés avant lui.
    data: Option<TempDir>,
}

struct RunningProcess {
    name: String,
    address: SocketAddr,
    /// Adresse en clair qui répond sur `/sante`.
    health: SocketAddr,
    log: PathBuf,
    child: Child,
}

struct Node {
    process: Process,
    public: SocketAddr,
    internal: SocketAddr,
    health: SocketAddr,
}

impl Running {
    /// Lit une page de l'application principale.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la réponse n'est pas 200.
    pub fn get(&self, path: &str) -> Result<String, EvolveError> {
        let address = self.processes[0].address;
        get(address, path, START_TIMEOUT).map_err(EvolveError::io("application"))
    }

    /// Adresse publique du service d'un module, sans passer par l'application.
    #[must_use]
    pub fn service_url(&self, module: &str) -> Option<String> {
        let process = self
            .processes
            .iter()
            .find(|process| process.name == module)?;
        Some(format!("https://{}", process.address))
    }

    /// Dossier du certificat de l'application, pour appeler un service à sa place.
    #[must_use]
    pub fn application_certificate(&self) -> Option<PathBuf> {
        let certificates = self.certificates.as_ref()?;
        Some(certificates.path().join(imbolo_codegen::APPLICATION))
    }

    /// Dossier des données d'essai, avec les messages écrits par l'application.
    #[must_use]
    pub fn data(&self) -> Option<&Path> {
        self.data.as_ref().map(TempDir::path)
    }

    /// Arrête le service d'un module, pour observer une panne.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le processus ne peut pas être arrêté.
    pub fn stop(&mut self, service: &str) -> Result<(), EvolveError> {
        for process in self
            .processes
            .iter_mut()
            .filter(|process| process.name == service)
        {
            process.child.kill().map_err(EvolveError::io(service))?;
            process.child.wait().map_err(EvolveError::io(service))?;
        }
        Ok(())
    }
}

impl Drop for RunningProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Démarre les processus sur des adresses locales et attend qu'ils répondent.
///
/// # Errors
///
/// Renvoie une erreur si un binaire est absent ou si un processus ne répond pas.
pub fn launch(
    root: &Path,
    manifest: &Manifest,
    target: &Path,
    mode: &Mode,
) -> Result<Running, EvolveError> {
    let nodes = nodes(manifest, mode)?;
    // Des bases neuves à chaque test : les données du développeur restent intactes.
    let temporary = match mode {
        Mode::Test | Mode::Description => {
            Some(tempfile::tempdir().map_err(EvolveError::io("bases de test"))?)
        }
        Mode::Development { .. } => None,
    };
    let data = temporary
        .as_ref()
        .map_or(root, |directory| directory.path());
    let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let administrator = (*mode == Mode::Test).then(Administrator::random);
    let certificates = certificates(&nodes)?;
    let mut processes = Vec::new();
    for node in &nodes {
        let mut command = Command::new(binary(root, target, &node.process)?);
        command
            .current_dir(root)
            .envs(environment(node, &nodes, manifest))
            .env("FW_INTERNAL_TOKEN", &token)
            .env("FW_AUTO_MIGRATE", "1")
            .env("FW_DEVELOPMENT", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        if let Some(certificates) = &certificates {
            let directory = certificates.path().join(node.process.name());
            command.env("FW_TLS_DIRECTORY", directory);
        }
        if temporary.is_some() || std::env::var_os("FW_DATA_DIR").is_none() {
            command.env("FW_DATA_DIR", data);
        }
        if *mode == Mode::Description {
            command.env("FW_DESCRIPTION_ONLY", "1");
            for (variable, _) in Administrator::random().environment() {
                command.env_remove(variable);
            }
        }
        if let Some(administrator) = &administrator {
            command.envs(administrator.environment());
        }
        if temporary.is_some() {
            // Un test écrit ses messages dans un dossier : personne n'en reçoit.
            // Il envoie aussi plus de demandes qu'une personne.
            command
                .env("FW_RATE_LIMIT", "1000")
                .env("FW_REQUEST_LIMIT_PER_CLIENT", "1000")
                .env("FW_LOGIN_LIMIT", "1000")
                .env_remove("FW_MAIL_URL")
                .env_remove("FW_PUBLIC_URL");
        }
        processes.push(start(command, node, target, mode)?);
    }
    for process in &mut processes {
        wait_until_ready(process)?;
    }
    Ok(Running {
        base_url: format!("http://{}", nodes[0].public),
        administrator,
        processes,
        certificates,
        data: temporary,
    })
}

/// Certificats neufs à chaque lancement, dans un dossier privé supprimé à la fin.
fn certificates(nodes: &[Node]) -> Result<Option<TempDir>, EvolveError> {
    if nodes.len() < 2 {
        return Ok(None);
    }
    let failed = || EvolveError::io("création des certificats");
    let directory = tempfile::tempdir().map_err(failed())?;
    let names: Vec<_> = nodes.iter().map(|node| node.process.name()).collect();
    imbolo_certificates::issue(directory.path(), &names, &["127.0.0.1"]).map_err(failed())?;
    Ok(Some(directory))
}

fn nodes(manifest: &Manifest, mode: &Mode) -> Result<Vec<Node>, EvolveError> {
    let list = processes(manifest);
    let mut ports = free_addresses(list.len() * 3)?.into_iter();
    let mut nodes = Vec::new();
    for process in list {
        if let (Some(public), Some(internal), Some(health)) =
            (ports.next(), ports.next(), ports.next())
        {
            nodes.push(Node {
                process,
                public,
                internal,
                health,
            });
        }
    }
    if let (Mode::Development { address }, Some(application)) = (mode, nodes.first_mut()) {
        application.public = *address;
    }
    Ok(nodes)
}

fn binary(root: &Path, target: &Path, process: &Process) -> Result<PathBuf, EvolveError> {
    let name = match &process.service {
        Some(module) => format!("{module}-service"),
        None => application_name(root).map_err(PlanError::from)?,
    };
    let name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    Ok(target.join("debug").join(name))
}

fn start(
    mut command: Command,
    node: &Node,
    target: &Path,
    mode: &Mode,
) -> Result<RunningProcess, EvolveError> {
    let name = node.process.name();
    let logs = target.join("fw-logs");
    fs::create_dir_all(&logs).map_err(EvolveError::io("création des journaux"))?;
    let log = logs.join(format!("{name}.log"));
    let output = File::create(&log).map_err(EvolveError::io("création d'un journal"))?;
    match mode {
        Mode::Test | Mode::Description => command.stderr(output),
        Mode::Development { .. } => command.stderr(Stdio::inherit()),
    };
    let child = command
        .spawn()
        .map_err(EvolveError::io(format!("lancement de {name}")))?;
    Ok(RunningProcess {
        name: name.to_owned(),
        address: node.public,
        health: match node.process.service {
            Some(_) => node.health,
            None => node.public,
        },
        log,
        child,
    })
}

fn environment(node: &Node, nodes: &[Node], manifest: &Manifest) -> Vec<(String, String)> {
    let mut variables = vec![
        ("FW_ADDRESS".to_owned(), node.public.to_string()),
        ("FW_INTERNAL_ADDRESS".to_owned(), node.internal.to_string()),
        ("FW_HEALTH_ADDRESS".to_owned(), node.health.to_string()),
    ];
    for other in nodes {
        if let (None, Some(module)) = (&node.process.service, &other.process.service) {
            variables.push((
                public_url_variable(module),
                format!("https://{}", other.public),
            ));
        }
        for module in node.process.reached(manifest) {
            if other.process.modules.contains(&module) {
                let url = format!("https://{}", other.internal);
                variables.push((internal_url_variable(&module), url));
            }
        }
    }
    variables
}

/// Réserve des ports ensemble pour qu'ils soient distincts, puis les libère.
fn free_addresses(count: usize) -> Result<Vec<SocketAddr>, EvolveError> {
    let listeners: std::io::Result<Vec<_>> = (0..count)
        .map(|_| TcpListener::bind("127.0.0.1:0"))
        .collect();
    let listeners = listeners.map_err(EvolveError::io("recherche d'un port libre"))?;
    let addresses = listeners
        .iter()
        .map(TcpListener::local_addr)
        .collect::<std::io::Result<_>>();
    addresses.map_err(EvolveError::io("recherche d'un port libre"))
}

fn wait_until_ready(process: &mut RunningProcess) -> Result<(), EvolveError> {
    let deadline = Instant::now() + START_TIMEOUT;
    while Instant::now() < deadline && matches!(process.child.try_wait(), Ok(None)) {
        if is_healthy(process.health) {
            return Ok(());
        }
        sleep(POLL);
    }
    let log = tail(&fs::read_to_string(&process.log).unwrap_or_default());
    Err(EvolveError::NotReady {
        name: process.name.clone(),
        log,
    })
}

fn is_healthy(address: SocketAddr) -> bool {
    get(address, "/sante", POLL * 40).is_ok()
}

/// Lit une page. HTTP/1.0 garantit une réponse d'un seul tenant.
fn get(address: SocketAddr, path: &str, timeout: Duration) -> std::io::Result<String> {
    let mut stream = TcpStream::connect_timeout(&address, POLL * 10)?;
    stream.set_read_timeout(Some(timeout))?;
    write!(stream, "GET {path} HTTP/1.0\r\nHost: localhost\r\n\r\n")?;
    let mut response = String::new();
    stream.read_to_string(&mut response)?;
    let (head, body) = response.split_once("\r\n\r\n").unwrap_or_default();
    let status = head.split_whitespace().nth(1);
    if status == Some("200") {
        return Ok(body.to_owned());
    }
    let status = status.unwrap_or("absente");
    Err(std::io::Error::other(format!(
        "réponse {status} pour {path}"
    )))
}
