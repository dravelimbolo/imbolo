//! Commande `fw sbom`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::{env, fs};

use anyhow::{Context, bail};
use clap::Args;
use serde_json::{Value, json};
use toml_edit::DocumentMut;

#[derive(Debug, Args)]
pub struct Arguments {
    /// Fichier à écrire
    #[arg(long, value_name = "FICHIER", default_value = "sbom.json")]
    output: PathBuf,
}

/// Écrit l'inventaire CycloneDX de toutes les crates de `Cargo.lock`.
pub fn run(directory: Option<&Path>, arguments: &Arguments) -> anyhow::Result<ExitCode> {
    let directory = directory.map_or_else(env::current_dir, |path| Ok(path.to_owned()))?;
    let metadata = metadata(&directory)?;
    let root = metadata["workspace_root"].as_str().unwrap_or_default();
    let lock = Path::new(root).join("Cargo.lock");
    let lock = fs::read_to_string(&lock).with_context(|| lock.display().to_string())?;
    let document = inventory(&metadata, &checksums(&lock)?);
    let count = document["components"].as_array().map_or(0, Vec::len);
    fs::write(&arguments.output, serde_json::to_string_pretty(&document)?)
        .with_context(|| format!("écriture de {}", arguments.output.display()))?;
    println!(
        "{count} composants écrits dans {}",
        arguments.output.display()
    );
    Ok(ExitCode::SUCCESS)
}

/// `--locked` garantit que l'inventaire décrit exactement le fichier `Cargo.lock` présent.
fn metadata(directory: &Path) -> anyhow::Result<Value> {
    let output = Command::new("cargo")
        .args([
            "metadata",
            "--format-version",
            "1",
            "--locked",
            "--all-features",
        ])
        .current_dir(directory)
        .output()
        .context("cargo metadata")?;
    if !output.status.success() {
        bail!("{}", String::from_utf8_lossy(&output.stderr).trim_end());
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

type Checksums = BTreeMap<(String, String), String>;

/// Empreinte de chaque crate téléchargée, par nom et version.
fn checksums(lock: &str) -> anyhow::Result<Checksums> {
    let document: DocumentMut = lock.parse().context("Cargo.lock")?;
    let packages = document
        .get("package")
        .and_then(|item| item.as_array_of_tables());
    let packages = packages.into_iter().flatten().filter_map(|package| {
        let text = |name| Some(package.get(name)?.as_str()?.to_owned());
        Some(((text("name")?, text("version")?), text("checksum")?))
    });
    Ok(packages.collect())
}

fn inventory(metadata: &Value, checksums: &Checksums) -> Value {
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let packages = list(&metadata["packages"]);
    let mut references: BTreeMap<&str, String> = BTreeMap::new();
    for package in &packages {
        references.insert(
            package["id"].as_str().unwrap_or_default(),
            reference(package),
        );
    }
    let components: Vec<_> = packages
        .iter()
        .map(|package| component(package, checksums))
        .collect();
    let nodes = list(&metadata["resolve"]["nodes"]);
    let find = |id: &Value| references.get(id.as_str().unwrap_or_default());
    let dependencies: Vec<_> = nodes
        .iter()
        .map(|node| {
            let used: Vec<_> = list(&node["dependencies"])
                .iter()
                .filter_map(find)
                .cloned()
                .collect();
            json!({ "ref": find(&node["id"]), "dependsOn": used })
        })
        .collect();
    json!({
        "bomFormat": "CycloneDX",
        "specVersion": "1.6",
        "version": 1,
        "components": components,
        "dependencies": dependencies,
    })
}

fn component(package: &Value, checksums: &Checksums) -> Value {
    let text = |name: &str| package[name].as_str().unwrap_or_default().to_owned();
    let (name, version) = (text("name"), text("version"));
    let mut component = json!({
        "type": "library",
        "bom-ref": reference(package),
        "name": name,
        "version": version,
        "purl": reference(package),
    });
    if let Some(license) = package["license"].as_str() {
        // Ancienne écriture admise par crates.io mais pas par la norme SPDX.
        let license = license.replace('/', " OR ");
        component["licenses"] = json!([{ "expression": license }]);
    }
    if let Some(checksum) = checksums.get(&(name, version)) {
        component["hashes"] = json!([{ "alg": "SHA-256", "content": checksum }]);
    }
    component
}

/// Identifiant normalisé. Une crate du projet ne doit pas passer pour une crate publiée.
fn reference(package: &Value) -> String {
    let text = |name: &str| package[name].as_str().unwrap_or_default();
    let name = format!("pkg:cargo/{}@{}", text("name"), text("version"));
    match package["source"].as_str() {
        Some(source) if source.starts_with("registry+") => name,
        Some(_) => format!("{name}?origine=git"),
        None => format!("{name}?origine=locale"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decrit_les_composants_et_leurs_liens() {
        let metadata = json!({
            "packages": [
                { "id": "a", "name": "app", "version": "0.1.0", "source": null, "license": null },
                { "id": "b", "name": "serde", "version": "1.0.0", "license": "MIT/Apache-2.0",
                  "source": "registry+https://github.com/rust-lang/crates.io-index" },
            ],
            "resolve": { "nodes": [
                { "id": "a", "dependencies": ["b"] },
                { "id": "b", "dependencies": [] },
            ] },
        });
        let lock = "[[package]]\nname = \"serde\"\nversion = \"1.0.0\"\nchecksum = \"abc\"\n";
        let document = inventory(&metadata, &checksums(lock).unwrap());
        let serde = &document["components"][1];
        assert_eq!(serde["purl"], "pkg:cargo/serde@1.0.0");
        assert_eq!(serde["licenses"][0]["expression"], "MIT OR Apache-2.0");
        assert_eq!(serde["hashes"][0]["content"], "abc");
        assert_eq!(
            document["dependencies"][0]["dependsOn"],
            json!(["pkg:cargo/serde@1.0.0"])
        );
        assert_eq!(
            document["components"][0]["bom-ref"],
            "pkg:cargo/app@0.1.0?origine=locale"
        );
    }
}
