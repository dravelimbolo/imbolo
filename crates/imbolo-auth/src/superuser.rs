//! Création d'un administrateur en ligne de commande, lancée par `fw superuser`.

use std::io::{self, BufRead, IsTerminal, Write};

use imbolo_data::sea_orm::DatabaseConnection;
use imbolo_runtime::{Error, ErrorKind, Result};

use crate::accounts::normalize_email;
use crate::{ADMINISTRATOR, Accounts, Settings};

/// Accepte de donner le rôle à un compte existant, sans poser la question.
const PROMOTE: &str = "--promote";

/// Crée un administrateur, ou donne ce rôle à un compte existant. Rend la phrase à afficher.
///
/// `arguments` contient au plus une adresse et `--promote`. Le mot de passe est demandé au
/// terminal, ou lu sur la première ligne de l'entrée : un argument resterait visible dans la
/// liste des processus et dans l'historique.
///
/// # Errors
///
/// Renvoie une erreur si une valeur est refusée ou si la personne ne confirme pas.
pub async fn run(database: DatabaseConnection, arguments: Vec<String>) -> Result<String> {
    let promotes = arguments.iter().any(|argument| argument == PROMOTE);
    let email = arguments.into_iter().find(|argument| argument != PROMOTE);
    let email = email.map_or_else(|| ask("Adresse électronique : "), Ok)?;
    let email = normalize_email(&email)?;
    let accounts = Accounts::new(database, Settings::default());
    if let Some(account) = accounts.store.find_by_email(&email).await? {
        let mut roles = accounts.store.roles(account.id).await?;
        if roles.iter().any(|role| role == ADMINISTRATOR) {
            return Ok(format!("{email} est déjà administrateur"));
        }
        if !promotes && !confirm(&email)? {
            return Err(refused("rien n'a été modifié"));
        }
        roles.push(ADMINISTRATOR.to_owned());
        accounts.store.replace_roles(account.id, &roles).await?;
        return Ok(format!(
            "{email} est maintenant administrateur, avec le même mot de passe"
        ));
    }
    let password = password()?;
    let roles = [ADMINISTRATOR.to_owned()];
    accounts.create(&email, password, &roles).await?;
    Ok(format!("administrateur {email} créé"))
}

fn confirm(email: &str) -> Result<bool> {
    if !io::stdin().is_terminal() {
        return Err(refused(
            "ce compte existe déjà : ajouter --promote pour le rendre administrateur",
        ));
    }
    let answer = ask(&format!(
        "Le compte {email} existe déjà. Le rendre administrateur ? (oui/non) "
    ))?;
    Ok(answer.eq_ignore_ascii_case("oui"))
}

fn password() -> Result<String> {
    if !io::stdin().is_terminal() {
        return line();
    }
    let hidden = |question| rpassword::prompt_password(question).map_err(unreadable);
    let password = hidden("Mot de passe, 12 caractères au moins : ")?;
    if hidden("Le même mot de passe : ")? == password {
        return Ok(password);
    }
    Err(refused("les deux mots de passe sont différents"))
}

fn ask(question: &str) -> Result<String> {
    let mut output = io::stderr();
    write!(output, "{question}").map_err(unreadable)?;
    output.flush().map_err(unreadable)?;
    Ok(line()?.trim().to_owned())
}

fn line() -> Result<String> {
    let mut line = String::new();
    io::stdin()
        .lock()
        .read_line(&mut line)
        .map_err(unreadable)?;
    Ok(line.trim_end_matches(['\r', '\n']).to_owned())
}

#[allow(clippy::needless_pass_by_value)]
fn unreadable(error: io::Error) -> Error {
    refused(&format!("terminal illisible : {error}"))
}

fn refused(message: &str) -> Error {
    Error::new(ErrorKind::Invalid, message)
}
