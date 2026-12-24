//! Autorité propre à une application.

use std::io;
use std::time::SystemTime;

use rcgen::{
    BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair,
    KeyUsagePurpose,
};

use crate::store::{AUTHORITY_CERTIFICATE, CERTIFICATE, KEY, Store};
use crate::{AUTHORITY_LIFETIME, DAY, LIFETIME};

pub(crate) struct Authority {
    issuer: Issuer<'static, KeyPair>,
    certificate: String,
}

impl Authority {
    pub fn create(store: &Store, now: SystemTime) -> io::Result<Self> {
        let key = KeyPair::generate().map_err(io::Error::other)?;
        let end = now + AUTHORITY_LIFETIME;
        let mut params = params();
        limit(&mut params, now, end);
        let certificate = params.self_signed(&key).map_err(io::Error::other)?.pem();
        let files = [
            (KEY, &*key.serialize_pem()),
            (AUTHORITY_CERTIFICATE, &certificate),
        ];
        store.replace(&files, end)?;
        Ok(Self {
            issuer: Issuer::new(params, key),
            certificate,
        })
    }

    /// Le nom et les usages de l'autorité ne changent pas : seule la clé est relue.
    pub fn load(store: &Store) -> io::Result<Self> {
        let key = KeyPair::from_pem(&store.read(KEY)?).map_err(io::Error::other)?;
        Ok(Self {
            issuer: Issuer::new(params(), key),
            certificate: store.read(AUTHORITY_CERTIFICATE)?,
        })
    }

    pub fn certificate(&self) -> &str {
        &self.certificate
    }

    pub fn issue(
        &self,
        store: &Store,
        name: &str,
        aliases: &[&str],
        now: SystemTime,
    ) -> io::Result<()> {
        let names = std::iter::once(&name)
            .chain(aliases)
            .map(ToString::to_string);
        let mut params =
            CertificateParams::new(names.collect::<Vec<_>>()).map_err(io::Error::other)?;
        let end = now + LIFETIME;
        limit(&mut params, now, end);
        params.distinguished_name.push(DnType::CommonName, name);
        params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        // Un même processus appelle et reçoit.
        params.extended_key_usages = vec![
            ExtendedKeyUsagePurpose::ClientAuth,
            ExtendedKeyUsagePurpose::ServerAuth,
        ];
        params.use_authority_key_identifier_extension = true;
        let key = KeyPair::generate().map_err(io::Error::other)?;
        let certificate = params.signed_by(&key, &self.issuer);
        let certificate = certificate.map_err(io::Error::other)?.pem();
        let files = [
            (KEY, &*key.serialize_pem()),
            (CERTIFICATE, &certificate),
            (AUTHORITY_CERTIFICATE, &self.certificate),
        ];
        store.replace(&files, end)
    }
}

fn params() -> CertificateParams {
    let mut params = CertificateParams::default();
    params.distinguished_name = rcgen::DistinguishedName::new();
    let name = "Autorité interne de l'application";
    params.distinguished_name.push(DnType::CommonName, name);
    params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign];
    params
}

/// Commence un jour plus tôt : deux machines n'ont pas exactement la même heure.
fn limit(params: &mut CertificateParams, now: SystemTime, end: SystemTime) {
    params.not_before = (now - DAY).into();
    params.not_after = end.into();
}
