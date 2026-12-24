//! Jetons de session.

use std::fmt::Write as _;

use imbolo_runtime::{Error, ErrorKind, Result};
use sha2::{Digest, Sha256};

/// Tire un jeton de 256 bits avec le générateur du système.
pub(crate) fn random() -> Result<String> {
    let mut bytes = [0; 32];
    fill(&mut bytes)?;
    Ok(hexadecimal(&bytes))
}

/// Remplit une suite d'octets avec le générateur du système.
pub(crate) fn fill(bytes: &mut [u8]) -> Result<()> {
    getrandom::fill(bytes).map_err(|error| {
        tracing::error!("générateur aléatoire : {error}");
        Error::new(ErrorKind::Internal, "erreur interne")
    })
}

/// Seule l'empreinte est stockée : lire la base ne donne accès à aucune session.
///
/// Une empreinte rapide suffit, car le jeton est aléatoire et non choisi par une personne.
pub(crate) fn digest(token: &str) -> String {
    hexadecimal(&Sha256::digest(token))
}

fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tire_des_jetons_differents() {
        let (first, second) = (random().unwrap(), random().unwrap());
        assert_eq!(first.len(), 64);
        assert_ne!(first, second);
        assert_ne!(digest(&first), first);
    }

    #[test]
    fn empreinte_conforme_a_sha_256() {
        let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(digest("abc"), expected);
    }
}
