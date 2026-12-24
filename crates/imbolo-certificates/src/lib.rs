//! Certificats des processus d'une même application.
//!
//! Chaque processus a son dossier, qui contient son certificat, sa clé et
//! l'autorité à laquelle il fait confiance. La clé de l'autorité reste dans un
//! dossier à part, qu'aucun processus ne reçoit.

mod authority;
mod store;

use std::io;
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, SystemTime};

use authority::Authority;
use store::Store;

/// Dossier de l'autorité.
pub const AUTHORITY: &str = "autorite";
/// Dossier où les certificats sont écrits.
pub const DIRECTORY_VARIABLE: &str = "FW_TLS_DIRECTORY";

const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const AUTHORITY_LIFETIME: Duration = Duration::from_secs(3_650 * DAY.as_secs());
const LIFETIME: Duration = Duration::from_secs(365 * DAY.as_secs());
/// Un certificat est remplacé quand il lui reste moins que cette durée.
const RENEWAL: Duration = Duration::from_secs(90 * DAY.as_secs());

/// Crée les certificats absents ou proches de leur fin, et rend les noms concernés.
///
/// Relancer cette fonction garde l'autorité et les certificats encore valables :
/// les processus en marche continuent à se reconnaître. `aliases` ajoute des
/// adresses, comme `127.0.0.1` en développement.
///
/// # Errors
///
/// Renvoie une erreur si un nom est refusé ou si le dossier n'est pas accessible.
pub fn issue(root: &Path, names: &[&str], aliases: &[&str]) -> io::Result<Vec<String>> {
    issue_at(root, names, aliases, SystemTime::now())
}

fn issue_at(
    root: &Path,
    names: &[&str],
    aliases: &[&str],
    now: SystemTime,
) -> io::Result<Vec<String>> {
    let store = Store::open(&root.join(AUTHORITY))?;
    // Une autorité dure plus longtemps que tous les certificats qu'elle signe.
    let authority = if store.is_valid(now + LIFETIME + DAY)? {
        Authority::load(&store)?
    } else {
        Authority::create(&store, now)?
    };
    let mut issued = Vec::new();
    for name in names {
        let store = Store::open(&root.join(name))?;
        if !(store.is_valid(now + RENEWAL)? && store.trusts(authority.certificate())?) {
            authority.issue(&store, name, aliases, now)?;
            issued.push((*name).to_owned());
        }
    }
    Ok(issued)
}

/// Programme lancé avant les processus. Il lit le dossier dans `FW_TLS_DIRECTORY`.
pub fn run(names: &[&str]) -> ExitCode {
    let result = std::env::var(DIRECTORY_VARIABLE)
        .map_err(|_| io::Error::other(format!("la variable {DIRECTORY_VARIABLE} est obligatoire")))
        .and_then(|directory| issue(Path::new(&directory), names, &[]));
    match result {
        Ok(issued) if issued.is_empty() => println!("Certificats : déjà à jour"),
        Ok(issued) => println!("Certificats créés : {}", issued.join(", ")),
        Err(error) => {
            eprintln!("certificats : {error}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::fs;

    use super::*;

    #[test]
    fn garde_ce_qui_est_valable_et_renouvelle_le_reste() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        let now = SystemTime::now();
        let issue = |names: &[&str], days| issue_at(root, names, &[], now + DAY * days).unwrap();
        let read = |path: &str| fs::read_to_string(root.join(path)).unwrap();

        assert_eq!(
            issue(&["application", "stock"], 0),
            ["application", "stock"]
        );
        let authority = read("autorite/autorite.pem");
        assert_eq!(read("stock/autorite.pem"), authority);
        assert!(issue(&["application", "stock"], 200).is_empty());
        // Un module extrait plus tard rejoint la même autorité.
        assert_eq!(
            issue(&["application", "commandes", "stock"], 1),
            ["commandes"]
        );
        assert_eq!(
            issue(&["application", "stock"], 300),
            ["application", "stock"]
        );
        assert_eq!(read("autorite/autorite.pem"), authority);
        // Une nouvelle autorité remplace tous les certificats.
        assert_eq!(
            issue(&["application", "stock"], 3_400),
            ["application", "stock"]
        );
        assert_ne!(read("stock/autorite.pem"), authority);
        // Une écriture interrompue est reprise.
        fs::remove_file(root.join("stock/expiration")).unwrap();
        assert_eq!(issue(&["application", "stock"], 3_400), ["stock"]);
    }

    #[cfg(unix)]
    #[test]
    fn reserve_les_cles_a_leur_proprietaire() {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempfile::tempdir().unwrap();
        issue(directory.path(), &["stock"], &[]).unwrap();
        for path in ["autorite/cle.pem", "stock/cle.pem"] {
            let metadata = fs::metadata(directory.path().join(path)).unwrap();
            assert_eq!(metadata.permissions().mode() & 0o777, 0o600, "{path}");
        }
        assert!(!directory.path().join("stock/autorite.key").exists());
    }
}
