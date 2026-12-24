//! Commande `fw serve`.

use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::path::Path;
use std::process::ExitCode;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use anyhow::Context;
use clap::Args;
use imbolo_evolve::{Mode, Running};
use notify::{EventKind, RecursiveMode, Watcher};

use crate::project::Project;

/// Attente après une modification, pour regrouper les enregistrements rapprochés.
const QUIET_PERIOD: Duration = Duration::from_millis(200);
/// `target` n'est pas surveillé : la compilation y écrit sans cesse.
const WATCHED: [&str; 5] = ["app", "contracts", "generated", "interface", "modules"];

#[derive(Debug, Args)]
pub struct Arguments {
    /// Port local de l'application
    #[arg(long, default_value_t = 3000)]
    port: u16,
}

enum Event {
    Changed,
    Stopped,
}

/// Sert l'application jusqu'à Ctrl+C.
pub fn run(mut project: Project, arguments: &Arguments) -> anyhow::Result<ExitCode> {
    let (sender, events) = channel();
    let stop = sender.clone();
    ctrlc::set_handler(move || drop(stop.send(Event::Stopped))).context("gestion de Ctrl+C")?;
    let _watcher = watch(&project.root, sender)?;
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, arguments.port));
    // L'application qui l'occupe répondrait à la place de celle-ci.
    drop(TcpListener::bind(address).with_context(|| {
        let port = arguments.port;
        format!("le port {port} est indisponible : arrêter l'autre application, ou en choisir un avec --port")
    })?);
    let mode = Mode::Development { address };
    if project.manifest.client().is_some() {
        println!(
            "Client : lancer FW_API_URL=http://127.0.0.1:{} npm run dev --prefix client, puis ouvrir http://localhost:5173/app/",
            arguments.port
        );
    }
    let mut running = None;
    loop {
        reload(&mut project, &mode, &mut running);
        if !wait_for_change(&events) {
            println!("Arrêt");
            return Ok(ExitCode::SUCCESS);
        }
    }
}

/// Remplace l'application si la nouvelle version compile, sinon garde l'ancienne.
fn reload(project: &mut Project, mode: &Mode, running: &mut Option<Running>) {
    println!("Compilation...");
    let result = Project::open(Some(&project.root)).and_then(|new| {
        let target = imbolo_evolve::target_directory(&new.root);
        imbolo_evolve::build(&new.root, &target)?;
        *running = None;
        *running = Some(imbolo_evolve::launch(
            &new.root,
            &new.manifest,
            &target,
            mode,
        )?);
        *project = new;
        Ok(())
    });
    match (result, running) {
        (Ok(()), Some(running)) => println!("Application prête sur {}", running.base_url),
        (Err(error), Some(_)) => eprintln!("{error:#}\nVersion précédente conservée"),
        (Err(error), None) => eprintln!("{error:#}\nEn attente d'une correction"),
        (Ok(()), None) => {}
    }
}

fn watch(root: &Path, sender: Sender<Event>) -> anyhow::Result<impl Watcher + use<>> {
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        // Lire un fichier produit aussi des événements : ils ne comptent pas.
        let is_change = event.is_ok_and(|event| {
            let is_write = matches!(
                event.kind,
                EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)
            );
            is_write && event.paths.iter().any(|path| is_source(path))
        });
        if is_change {
            let _ = sender.send(Event::Changed);
        }
    })
    .context("surveillance des fichiers")?;
    for directory in WATCHED {
        let path = root.join(directory);
        if path.is_dir() {
            watcher.watch(&path, RecursiveMode::Recursive)?;
        }
    }
    // Le dossier entier : un éditeur remplace souvent le fichier au lieu de l'écrire.
    watcher.watch(root, RecursiveMode::NonRecursive)?;
    Ok(watcher)
}

fn is_source(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        ["css", "html", "rs", "toml"]
            .iter()
            .any(|e| extension == *e)
    })
}

/// Attend une modification puis un moment de calme. Rend `false` pour un arrêt.
fn wait_for_change(events: &Receiver<Event>) -> bool {
    if !matches!(events.recv(), Ok(Event::Changed)) {
        return false;
    }
    loop {
        match events.recv_timeout(QUIET_PERIOD) {
            Ok(Event::Changed) => {}
            Err(RecvTimeoutError::Timeout) => return true,
            Ok(Event::Stopped) | Err(RecvTimeoutError::Disconnected) => return false,
        }
    }
}
