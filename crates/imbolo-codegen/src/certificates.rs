//! Programme qui crée les certificats des processus, lancé avant eux.

use std::path::{Path, PathBuf};

use toml_edit::{InlineTable, Item, Value};

use crate::topology::Process;
use crate::wiring::{Files, HEADER, package};
use crate::{CodegenError, deployment};

/// Paquet généré. Le tiret évite toute confusion avec un module.
pub(crate) const PACKAGE: &str = "issue-certificates";

/// Un processus seul n'échange rien : aucun fichier n'est produit.
pub(crate) fn generate(
    root: &Path,
    processes: &[Process],
    files: &mut Files,
) -> Result<(), CodegenError> {
    if processes.len() < 2 {
        return Ok(());
    }
    let names: Vec<_> = processes
        .iter()
        .map(|process| format!("{:?}", process.name()))
        .collect();
    let main = format!(
        "//! Certificats des processus. {HEADER}\n\nuse std::process::ExitCode;\n\nfn main() -> ExitCode {{ imbolo_certificates::run(&[{}]) }}\n",
        names.join(", ")
    );
    let cargo = format!(
        "{}imbolo-certificates = {}\n\n[lints]\nworkspace = true\n",
        package(PACKAGE),
        dependency(root)?
    );
    let directory = Path::new("generated").join(PACKAGE);
    files.insert(directory.join("Cargo.toml"), cargo);
    files.insert(directory.join("src/main.rs"), main);
    Ok(())
}

/// Même origine que `imbolo-runtime`. Le `Cargo.toml` du projet n'a donc pas à changer.
fn dependency(root: &Path) -> Result<InlineTable, CodegenError> {
    let path = PathBuf::from("Cargo.toml");
    let document = deployment::read(&root.join(&path))?;
    let runtime = document
        .get("workspace")
        .and_then(|item| item.get("dependencies")?.get("imbolo-runtime"))
        .and_then(Item::as_value)
        .and_then(Value::as_inline_table);
    let Some(runtime) = runtime else {
        return Err(CodegenError::Unsupported {
            path,
            message: "workspace.dependencies.imbolo-runtime doit indiquer version, path ou git"
                .to_owned(),
        });
    };
    let mut table = InlineTable::new();
    for (key, value) in runtime {
        match (key, value.as_str()) {
            ("path", Some(runtime)) => {
                let certificates = Path::new(runtime).with_file_name("imbolo-certificates");
                // Un chemin relatif part du dossier de la crate générée.
                let certificates = Path::new("../..").join(certificates);
                table.insert(key, certificates.to_string_lossy().as_ref().into());
            }
            ("git" | "rev" | "tag" | "branch" | "version", Some(text)) => {
                table.insert(key, text.into());
            }
            _ => {}
        }
    }
    Ok(table)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn suit_l_origine_du_framework() {
        let directory = tempfile::tempdir().unwrap();
        for (runtime, expected) in [
            (
                r#"{ path = "../fw/crates/imbolo-runtime" }"#,
                r#"{ path = "../../../fw/crates/imbolo-certificates" }"#,
            ),
            (
                r#"{ path = "/fw/crates/imbolo-runtime", features = ["x"] }"#,
                r#"{ path = "/fw/crates/imbolo-certificates" }"#,
            ),
            (
                r#"{ git = "https://exemple.fr/fw", tag = "v1" }"#,
                r#"{ git = "https://exemple.fr/fw", tag = "v1" }"#,
            ),
            (
                r#"{ version = "0.1.0", features = ["x"] }"#,
                r#"{ version = "0.1.0" }"#,
            ),
        ] {
            let text = format!("[workspace.dependencies]\nimbolo-runtime = {runtime}\n");
            std::fs::write(directory.path().join("Cargo.toml"), text).unwrap();
            let found = dependency(directory.path()).unwrap();
            assert_eq!(found.to_string(), expected);
        }
    }
}
