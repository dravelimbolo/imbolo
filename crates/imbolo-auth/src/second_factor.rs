//! Double authentification : code à usage unique (TOTP) ou code de secours.

use std::net::IpAddr;

use imbolo_runtime::{Error, ErrorKind, Result};
use qrcode::QrCode;
use qrcode::render::svg;
use totp_rs::{Builder, Secret, Totp};

use crate::accounts::{Accounts, now, unknown_account};
use crate::store::Account;
use crate::token;

const RECOVERY_CODES: usize = 10;
/// 80 bits par code : une empreinte rapide suffit à le protéger.
const RECOVERY_CODE_LENGTH: usize = 20;

/// Informations à enregistrer dans l'application du téléphone.
pub struct Enrolment {
    /// Secret à saisir si le code QR ne peut pas être lu.
    pub secret: String,
    pub(crate) url: String,
}

impl Enrolment {
    /// Code QR en SVG, à placer dans une page.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si l'adresse du compte est trop longue pour un code QR.
    pub fn qr_code(&self) -> Result<String> {
        let code = QrCode::new(&self.url).map_err(|error| failure(&error))?;
        let mut image = code.render::<svg::Color<'_>>();
        let text = image.min_dimensions(200, 200).build();
        // L'entête XML n'a pas sa place dans une page HTML.
        Ok(text
            .find("<svg")
            .map_or_else(String::new, |start| text[start..].to_owned()))
    }
}

impl Accounts {
    /// Tire un secret, sans effet sur les connexions avant l'activation.
    pub(crate) async fn enrol(
        &self,
        id: i64,
        password: String,
        client: IpAddr,
    ) -> Result<Enrolment> {
        let account = self.store.find(id).await?.ok_or_else(unknown_account)?;
        self.verify(&account.email, password, None, client).await?;
        let factor = self.store.second_factor(id).await?;
        if factor.is_some_and(|factor| factor.active) {
            return Err(Error::new(
                ErrorKind::Conflict,
                "la double authentification est déjà active",
            ));
        }
        let mut bytes = [0; 20];
        token::fill(&mut bytes)?;
        let totp = self.totp(Secret::from(bytes), &account.email)?;
        let secret = totp.secret().to_base32();
        self.store.prepare_second_factor(id, secret.clone()).await?;
        let url = totp.to_url().map_err(|error| failure(&error))?;
        Ok(Enrolment { secret, url })
    }

    /// Active le secret après un premier code valide. Rend les codes de secours, une seule fois.
    pub(crate) async fn activate(
        &self,
        id: i64,
        code: &str,
        client: IpAddr,
        session: &str,
    ) -> Result<Vec<String>> {
        let account = self.store.find(id).await?.ok_or_else(unknown_account)?;
        let attempt = self.attempt(&account.email, client)?;
        let factor = self.store.second_factor(id).await?;
        let Some(factor) = factor.filter(|factor| !factor.active) else {
            return Err(Error::new(
                ErrorKind::Conflict,
                "aucune activation en attente",
            ));
        };
        if !self.accepts_code(&account, &factor.secret, code).await? {
            return Err(wrong_code());
        }
        attempt.succeed();
        let codes: Result<Vec<_>> = (0..RECOVERY_CODES).map(|_| recovery_code()).collect();
        let codes = codes?;
        let digests = codes.iter().map(|code| digest(code)).collect();
        let session = token::digest(session);
        self.store
            .activate_second_factor(id, digests, &session)
            .await?;
        Ok(codes)
    }

    /// Retire la double authentification, avec le mot de passe et un code.
    pub(crate) async fn deactivate(
        &self,
        id: i64,
        password: String,
        code: String,
        client: IpAddr,
    ) -> Result<()> {
        let account = self.store.find(id).await?.ok_or_else(unknown_account)?;
        self.verify(&account.email, password, Some(code), client)
            .await?;
        self.store.remove_second_factor(id).await
    }

    /// Exige un code si le compte est protégé.
    pub(crate) async fn check_second_factor(
        &self,
        account: &Account,
        code: Option<&str>,
    ) -> Result<()> {
        let factor = self.store.second_factor(account.id).await?;
        let Some(factor) = factor.filter(|factor| factor.active) else {
            return Ok(());
        };
        let Some(code) = code.map(str::trim).filter(|code| !code.is_empty()) else {
            let mut error = Error::invalid_fields([("code", "est obligatoire")]);
            error.kind = ErrorKind::Unauthenticated;
            "code de double authentification requis".clone_into(&mut error.message);
            return Err(error);
        };
        // Un code de secours est trop long pour être deviné : il ouvre le compte même quand les
        // codes du téléphone sont suspendus par quelqu'un qui connaît le mot de passe.
        let recovery = digest(code);
        if self.store.use_recovery_code(account.id, &recovery).await? {
            return Ok(());
        }
        if !self.allows_code(account.id) {
            return Err(Error::new(
                ErrorKind::TooManyRequests,
                "trop de codes faux, réessayer dans une heure ou employer un code de secours",
            ));
        }
        if !self.accepts_code(account, &factor.secret, code).await? {
            return Err(wrong_code());
        }
        self.forgive_code(account.id);
        Ok(())
    }

    /// Un code valable est consommé : le présenter une seconde fois échoue.
    async fn accepts_code(&self, account: &Account, secret: &str, code: &str) -> Result<bool> {
        let secret = Secret::try_from_base32(secret).map_err(|error| failure(&error))?;
        let totp = self.totp(secret, &account.email)?;
        let step = totp.check(code, now().unsigned_abs());
        match step.and_then(|step| i64::try_from(step).ok()) {
            Some(step) => self.store.use_step(account.id, step).await,
            None => Ok(false),
        }
    }

    /// Réglages lus par toutes les applications : SHA-1, 6 chiffres, 30 secondes.
    fn totp(&self, secret: Secret, email: &str) -> Result<Totp> {
        let builder = Builder::new()
            .with_secret(secret)
            .with_issuer(Some(self.settings.issuer))
            .with_account_name(email);
        builder.build().map_err(|error| failure(&error))
    }
}

/// Lisible et recopiable : quatre groupes de cinq caractères.
fn recovery_code() -> Result<String> {
    let code = token::random()?;
    let groups: Vec<_> = (0..RECOVERY_CODE_LENGTH)
        .step_by(5)
        .map(|start| &code[start..start + 5])
        .collect();
    Ok(groups.join("-"))
}

fn digest(code: &str) -> String {
    let code: String = code.chars().filter(char::is_ascii_alphanumeric).collect();
    token::digest(&code.to_lowercase())
}

fn wrong_code() -> Error {
    Error::new(ErrorKind::Unauthenticated, "code incorrect ou déjà utilisé")
}

fn failure(cause: &dyn std::fmt::Display) -> Error {
    tracing::error!("double authentification : {cause}");
    Error::new(ErrorKind::Internal, "erreur interne")
}
