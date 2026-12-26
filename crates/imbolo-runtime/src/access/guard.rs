//! Vérification de l'identité et des droits, puis note de l'action réussie.

use std::pin::Pin;
use std::sync::Arc;

use axum::extract::{FromRequestParts, RawPathParams, Request, State};
use axum::http::{HeaderMap, request::Parts};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use super::{Access, Identity, cookie};
use crate::journal::{self, Deed};
use crate::{Error, ErrorKind, Result};

type Answer<T> = Pin<Box<dyn Future<Output = Result<T>> + Send>>;
type Verify = dyn Fn(String) -> Answer<Identity> + Send + Sync;
type Write = dyn Fn(i64, Deed) -> Answer<()> + Send + Sync;

/// Retrouve l'identité liée à un jeton. Sans vérificateur, personne n'est connecté.
#[derive(Clone, Default)]
pub struct Guard {
    verify: Option<Arc<Verify>>,
    journal: Option<Arc<Write>>,
}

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
        Self {
            verify: Some(Arc::new(move |token| Box::pin(verify(token)))),
            journal: None,
        }
    }

    /// Confie chaque action réussie à une fonction, avec le compte de son auteur.
    ///
    /// Une panne de cette fonction n'annule pas l'action : elle est seulement signalée.
    #[must_use]
    pub fn with_journal<F, A>(mut self, write: F) -> Self
    where
        F: Fn(i64, Deed) -> A + Send + Sync + 'static,
        A: Future<Output = Result<()>> + Send + 'static,
    {
        self.journal = Some(Arc::new(move |author, deed| Box::pin(write(author, deed))));
        self
    }

    /// Retire le journal, pour des écrans qui appellent eux-mêmes l'API : elle note déjà.
    #[must_use]
    pub fn without_journal(mut self) -> Self {
        self.journal = None;
        self
    }

    pub(crate) async fn identify(&self, headers: &HeaderMap) -> Result<Identity> {
        let token = cookie::SESSION.read(headers).ok_or_else(unauthenticated)?;
        let verify = self.verify.as_ref().ok_or_else(unauthenticated)?;
        verify(token).await
    }
}

/// Applique une règle. Rend la personne, sauf pour une URL publique.
pub(crate) async fn admit(
    guard: &Guard,
    access: Access,
    headers: &HeaderMap,
) -> Result<Option<Identity>> {
    if access == Access::Public {
        return Ok(None);
    }
    let identity = guard.identify(headers).await?;
    if !identity.passes(access) {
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
    let author = match admit(&guard, access, request.headers()).await {
        Ok(Some(identity)) => {
            let author = identity.id;
            request.extensions_mut().insert(identity);
            Some(author)
        }
        Ok(None) => None,
        Err(error) => return error.into_response(),
    };
    // Une connexion durable vérifie de nouveau la règle tant qu'elle reste ouverte.
    request.extensions_mut().insert(access);
    match (guard.journal, author) {
        (Some(write), Some(author)) if !request.method().is_safe() => {
            observe(&write, author, access, request, next).await
        }
        _ => next.run(request).await,
    }
}

/// Exécute la demande, puis note ce qu'elle a changé si elle a réussi.
async fn observe(
    write: &Arc<Write>,
    author: i64,
    access: Access,
    request: Request,
    next: Next,
) -> Response {
    let (mut parts, body) = request.into_parts();
    let parameters = RawPathParams::from_request_parts(&mut parts, &()).await;
    let element = parameters.ok().and_then(|parameters| {
        let mut parameters = parameters.iter();
        parameters.find_map(|(name, value)| (name == "id").then(|| value.to_owned()))
    });
    let implied = journal::implied(access, &parts.method, &element.unwrap_or_default());
    let request = Request::from_parts(parts, body);
    let (response, deeds) = journal::watch(next.run(request), implied).await;
    let status = response.status();
    if deeds.is_empty() || !(status.is_success() || status.is_redirection()) {
        return response;
    }
    let write = Arc::clone(write);
    // Une tâche à part : l'action est faite, même si le navigateur n'attend plus la réponse.
    let written = tokio::spawn(async move {
        for deed in deeds {
            if let Err(cause) = write(author, deed).await {
                tracing::error!(%cause, "action absente du journal");
            }
        }
    });
    if let Err(cause) = written.await {
        tracing::error!(%cause, "action absente du journal");
    }
    response
}

impl<S: Sync> FromRequestParts<S> for Identity {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self> {
        let identity = parts.extensions.get::<Self>().cloned();
        identity.ok_or_else(unauthenticated)
    }
}
