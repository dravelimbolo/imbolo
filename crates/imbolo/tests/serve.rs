//! `fw serve` : rechargement, erreur de compilation et arrêt.

#![allow(clippy::unwrap_used)]
#![cfg(unix)]

use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn get(port: u16, path: &str) -> Option<String> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).ok()?;
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"
    )
    .ok()?;
    let mut text = String::new();
    stream.read_to_string(&mut text).ok()?;
    Some(text)
}

#[track_caller]
fn eventually(what: &str, check: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(90);
    while !check() {
        assert!(Instant::now() < deadline, "attente trop longue : {what}");
        sleep(Duration::from_millis(50));
    }
}

#[test]
fn recharge_survit_a_une_erreur_et_s_arrete_proprement() {
    let parent = tempfile::tempdir().unwrap();
    let fw = |directory: &Path, arguments: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_fw"));
        command
            .args(arguments)
            .current_dir(directory)
            .stdin(Stdio::null());
        command.env(
            "CARGO_TARGET_DIR",
            concat!(env!("CARGO_TARGET_TMPDIR"), "/migrate"),
        );
        command
    };
    assert!(
        fw(
            parent.path(),
            &["new", "essai", "--no-git", "--interface", "aucun"]
        )
        .status()
        .unwrap()
        .success()
    );
    let root = parent.path().join("essai");
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let log = parent.path().join("journal");
    let output = fs::File::create(&log).unwrap();
    let mut command = fw(&root, &["serve", "--port", &port.to_string()]);
    command.stdout(output.try_clone().unwrap()).stderr(output);
    let mut server = Server(command.spawn().unwrap());
    let logged = |text: &str| fs::read_to_string(&log).unwrap().matches(text).count();
    eventually("démarrage", || logged("Application prête") == 1);
    assert!(get(port, "/sante").unwrap().contains("200 OK"));

    let main = root.join("app/src/main.rs");
    let original = fs::read_to_string(&main).unwrap();
    fs::write(&main, "fn main() {").unwrap();
    eventually("erreur affichée", || {
        logged("Version précédente conservée") == 1
    });
    assert!(get(port, "/sante").unwrap().contains("200 OK"));

    fs::write(&main, format!("{original}\n// modifié\n")).unwrap();
    eventually("rechargement", || logged("Application prête") == 2);
    assert!(get(port, "/sante").unwrap().contains("200 OK"));

    // La compilation ne doit pas se relancer elle-même.
    sleep(Duration::from_secs(1));
    assert_eq!(logged("Compilation..."), 3);

    let stop = Command::new("kill")
        .args(["-TERM", &server.0.id().to_string()])
        .status()
        .unwrap();
    assert!(stop.success());
    eventually("arrêt", || get(port, "/sante").is_none());
    assert!(server.0.wait().unwrap().success());
}

#[test]
fn refuse_un_port_occupe() {
    let parent = tempfile::tempdir().unwrap();
    let fw = |directory: &Path, arguments: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_fw"));
        command.args(arguments).current_dir(directory);
        command.stdin(Stdio::null()).output().unwrap()
    };
    let created = fw(
        parent.path(),
        &["new", "essai", "--no-git", "--interface", "aucun"],
    );
    assert!(created.status.success());
    // Une autre application, qui répond à la question « es-tu prête ? ».
    let other = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = other.local_addr().unwrap().port().to_string();
    std::thread::spawn(move || {
        for stream in other.incoming() {
            let _ = stream.unwrap().write_all(b"HTTP/1.0 200 OK\r\n\r\nok");
        }
    });
    let output = fw(&parent.path().join("essai"), &["serve", "--port", &port]);
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(
        text.contains(&format!("le port {port} est indisponible")),
        "{text}"
    );
    assert!(output.stdout.is_empty());
}
