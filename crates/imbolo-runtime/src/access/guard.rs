//! Vérification de l'identité et des droits.

use std::pin::Pin;
use std::sync::Arc;

use axum::extract::{FromRequestParts, Request, State};
use axum::http::{HeaderMap, request::Parts};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use super::{Access, Identity, cookie};
use crate::{Error, ErrorKind, Result};

type Answer = Pin<Box<dyn Future<Output = Result<Identity>> + Send>>;
type Verify = dyn Fn(String) -> Answer + Send + Sync;

/// Retrouve l'identité liée à un jeton. Sans vérificateur, personne n'est connecté.
#[derive(Clone, Default)]
pub struct Guard(Option<Arc<Verify>>);

impl Guard {
    /// Refuse toutes les URL qui ne sont pas publiques.
    #[must_use]
    pub fn closed() -> Self {
        Self::default()
    }

    /// Confie la vérification à une fonction, en général le contrat du module `auth`.
    ///
    /// Un jeton inconnu ou expiré doit donner [`ErrorKind::Unauthenticated`].
    #[must_use]
    pub fn new<F, A>(verify: F) -> Self
    where
        F: Fn(String) -> A + Send + Sync + 'static,
        A: Future<Output = Result<Identity>> + Send + 'static,
    {
        Self(Some(Arc::new(move |token| Box::pin(verify(token)))))
    }

    pub(crate) async fn identify(&self, headers: &HeaderMap) -> Result<Identity> {
        let token = cookie::SESSION.read(headers).ok_or_else(unauthenticated)?;
        let verify = self.0.as_ref().ok_or_else(unauthenticated)?;
        verify(token).await
    }
}

/// Applique une règle. Rend la personne, sauf pour une URL publique.
pub(crate) async fn admit(
    guard: &Guard,
    access: Access,
    headers: &HeaderMap,
) -> Result<Option<Identity>> {
    let role = match access {
        Access::Public => return Ok(None),
        Access::Authenticated => None,
        Access::Role(role) => Some(role),
    };
    let identity = guard.identify(headers).await?;
    if role.is_some_and(|role| !identity.has_role(role)) {
        return Err(Error::new(ErrorKind::Forbidden, "droit insuffisant"));
    }
    Ok(Some(identity))
}

fn unauthenticated() -> Error {
    Error::new(ErrorKind::Unauthenticated, "connexion requise")
}

/// S'exécute avant la fonction HTTP : une requête refusée n'a aucun effet.
pub(super) async fn enforce(
    State(access): State<Access>,
    mut request: Request,
    next: Next,
) -> Response {
    // Absent si les routes n'ont pas été assemblées par le câblage : tout est refusé.
    let guard = request.extensions().get::<Guard>().cloned();
    let guard = guard.unwrap_or_default();
    match admit(&guard, access, request.headers()).await {
        Ok(Some(identity)) => {
            request.extensions_mut().insert(identity);
        }
        Ok(None) => {}
        Err(error) => return error.into_response(),
    }
    // Une connexion durable vérifie de nouveau la règle tant qu'elle reste ouverte.
    request.extensions_mut().insert(access);
    next.run(request).await
}

impl<S: Sync> FromRequestParts<S> for Identity {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self> {
        let identity = parts.extensions.get::<Self>().cloned();
        identity.ok_or_else(unauthenticated)
    }
}
