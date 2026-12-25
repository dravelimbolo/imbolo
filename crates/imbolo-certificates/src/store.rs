//! Fichiers d'un certificat.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub(crate) const AUTHORITY_CERTIFICATE: &str = "autorite.pem";
pub(crate) const CERTIFICATE: &str = "certificat.pem";
pub(crate) const KEY: &str = "cle.pem";
/// Date de fin en secondes, écrite en dernier : son absence révèle une écriture interrompue.
const EXPIRATION: &str = "expiration";

pub(crate) struct Store(PathBuf);

impl Store {
    pub fn open(directory: &Path) -> io::Result<Self> {
        fs::create_dir_all(directory)?;
        Ok(Self(directory.to_owned()))
    }

    pub fn is_valid(&self, at: SystemTime) -> io::Result<bool> {
        let Some(text) = self.optional(EXPIRATION)? else {
            return Ok(false);
        };
        let end = text.trim().parse().map(Duration::from_secs);
        Ok(end.is_ok_and(|end| SystemTime::UNIX_EPOCH + end > at))
    }

    pub fn trusts(&self, authority: &str) -> io::Result<bool> {
        let found = self.optional(AUTHORITY_CERTIFICATE)?;
        Ok(found.is_some_and(|found| found == authority))
    }

    pub fn read(&self, name: &str) -> io::Result<String> {
        fs::read_to_string(self.0.join(name))
    }

    /// Remplace les fichiers. La date est retirée d'abord et remise à la fin.
    pub fn replace(&self, files: &[(&str, &str)], end: SystemTime) -> io::Result<()> {
        match fs::remove_file(self.0.join(EXPIRATION)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        for (name, content) in files {
            self.write(name, content)?;
        }
        let end = end.duration_since(SystemTime::UNIX_EPOCH);
        let end = end.map_err(io::Error::other)?.as_secs();
        self.write(EXPIRATION, &end.to_string())
    }

    fn optional(&self, name: &str) -> io::Result<Option<String>> {
        match self.read(name) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Écrit à côté puis renomme : un lecteur ne voit jamais un fichier incomplet.
    fn write(&self, name: &str, content: &str) -> io::Result<()> {
        let temporary = self.0.join(format!("{name}.nouveau"));
        // Un reste d'une écriture interrompue garderait ses anciens droits.
        match fs::remove_file(&temporary) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&temporary)?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        fs::rename(temporary, self.0.join(name))
    }
}
