//! Adresses du module, décrites pour la documentation.

use std::sync::Arc;

use axum::http::StatusCode;
use imbolo_runtime::access::{Access, Routes};

use super::*;

/// URL d'inscription, de connexion et de gestion des comptes.
pub fn routes(accounts: Arc<Accounts>) -> Routes {
    let administrator = Access::Role(ADMINISTRATOR);
    registration(accounts.sends_messages())
        .about("Comptes, sessions et droits")
        .get("/inscription", Access::Public, registration_state)
        .summary("Savoir si chacun peut créer son compte")
        .returns::<Registration>(StatusCode::OK)
        .post("/connexion", Access::Public, login)
        .summary("Se connecter")
        .description("Ouvre une session, gardée dans un cookie. `code` est demandé si la double authentification est active.")
        .accepts::<Login>()
        .returns::<Identity>(StatusCode::OK)
        .post("/deconnexion", Access::Public, logout)
        .summary("Se déconnecter")
        .answers(StatusCode::NO_CONTENT)
        .get("/moi", Access::Authenticated, me)
        .summary("Lire son identité, ses rôles et ses droits")
        .returns::<Identity>(StatusCode::OK)
        .get("/preferences", Access::Authenticated, preferences)
        .summary("Lire sa langue et son fuseau")
        .returns::<PreferencesBody>(StatusCode::OK)
        .put("/preferences", Access::Authenticated, set_preferences)
        .summary("Choisir sa langue et son fuseau")
        .accepts::<PreferencesBody>()
        .returns::<PreferencesBody>(StatusCode::OK)
        .put("/mot-de-passe", Access::Authenticated, change_password)
        .summary("Changer son mot de passe")
        .description("Ferme toutes les sessions, y compris celle-ci.")
        .accepts::<NewPassword>()
        .answers(StatusCode::NO_CONTENT)
        .get("/comptes", administrator, list)
        .summary("Comptes : lister")
        .parameters::<Listing>()
        .returns_list::<AccountResponse>(StatusCode::OK)
        .post("/comptes", administrator, add)
        .summary("Créer le compte d'une autre personne")
        .description("Fonctionne même si les inscriptions sont fermées.")
        .accepts::<NewAccount>()
        .returns::<Identity>(StatusCode::CREATED)
        .put("/comptes/{id}/roles", administrator, set_roles)
        .summary("Remplacer les rôles d'un compte")
        .accepts::<Roles>()
        .returns::<Identity>(StatusCode::OK)
        .delete("/comptes/{id}", administrator, delete)
        .summary("Compte : supprimer")
        .description("Ferme ses sessions et retire ses droits. Personne ne supprime son propre compte.")
        .answers(StatusCode::NO_CONTENT)
        .merge(groups::routes())
        .merge(journal::routes())
        .merge(second_factor())
        .merge(external())
        .with_state(accounts)
}

/// Avec les messages, l'adresse est confirmée avant la création du compte.
fn registration(sends_messages: bool) -> Routes<Arc<Accounts>> {
    if !sends_messages {
        return Routes::new()
            .post("/inscription", Access::Public, register)
            .summary("Créer un compte")
            .accepts::<Credentials>()
            .returns::<Identity>(StatusCode::CREATED);
    }
    Routes::new()
        .post("/inscription", Access::Public, invite)
        .summary("Demander la création d'un compte")
        .description(
            "Envoie un lien à cette adresse. La réponse ne dit pas si un compte existe déjà.",
        )
        .accepts::<Address>()
        .answers(StatusCode::ACCEPTED)
        .post("/mot-de-passe/oubli", Access::Public, forget)
        .summary("Demander un nouveau mot de passe")
        .description("Envoie un lien à cette adresse. La réponse ne dit pas si le compte existe.")
        .accepts::<Address>()
        .answers(StatusCode::ACCEPTED)
        .post("/mot-de-passe/choix", Access::Public, choose)
        .summary("Choisir son mot de passe")
        .description("Le jeton vient du lien reçu.")
        .accepts::<Choice>()
        .answers(StatusCode::NO_CONTENT)
}

fn second_factor() -> Routes<Arc<Accounts>> {
    Routes::new()
        .post("/double-authentification", Access::Authenticated, enrol)
        .summary("Préparer la double authentification")
        .description("Rend le secret à placer dans une application de codes. Elle reste inactive jusqu'à l'activation.")
        .accepts::<Password>()
        .returns::<EnrolmentResponse>(StatusCode::OK)
        .post(
            "/double-authentification/activation",
            Access::Authenticated,
            activate,
        )
        .summary("Activer la double authentification")
        .description("Rend des codes de secours, montrés une seule fois.")
        .accepts::<Code>()
        .returns::<RecoveryCodes>(StatusCode::OK)
        .post(
            "/double-authentification/retrait",
            Access::Authenticated,
            deactivate,
        )
        .summary("Retirer la double authentification")
        .accepts::<PasswordAndCode>()
        .answers(StatusCode::NO_CONTENT)
}

fn external() -> Routes<Arc<Accounts>> {
    Routes::new()
        .get("/externe", Access::Public, providers)
        .summary("Lister les fournisseurs de connexion")
        .returns_list::<String>(StatusCode::OK)
        // Le navigateur ouvre ces deux adresses. Le fournisseur connaît la seconde : aucune
        // version de l'API ne doit la changer.
        .page("/externe/{provider}", Access::Public, depart)
        .page("/externe/{provider}/retour", Access::Public, arrive)
        .post("/externe/{provider}/liaison", Access::Authenticated, link)
        .summary("Relier un fournisseur à son compte")
        .description("Rend l'adresse à ouvrir dans le navigateur.")
        .accepts::<Confirmation>()
        .returns::<LinkResponse>(StatusCode::OK)
        .get("/externe/liaisons", Access::Authenticated, linked)
        .summary("Lister les fournisseurs reliés à son compte")
        .returns_list::<String>(StatusCode::OK)
        .post("/externe/{provider}/retrait", Access::Authenticated, unlink)
        .summary("Retirer un fournisseur relié à son compte")
        .accepts::<Confirmation>()
        .answers(StatusCode::NO_CONTENT)
}
