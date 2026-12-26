//! Routes d'un module, chacune avec sa règle d'accès.

use std::hash::{DefaultHasher, Hash, Hasher};

use axum::handler::Handler;
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::{MethodFilter, MethodRouter, on};
use axum::{Extension, Router, middleware};
use utoipa::{IntoParams, ToSchema};

use super::Access;
use super::guard::{Guard, enforce};
use crate::documentation::{Document, Operation};

/// Adresse de l'API. Une version suivante aura la sienne, à côté de celle-ci.
pub const API_PREFIX: &str = "/api/v1";

/// Routes d'un module.
///
/// L'API est servie sous [`API_PREFIX`]. Les pages, les fichiers publics et les connexions
/// WebSocket gardent l'adresse écrite : ce ne sont pas des contrats à versionner.
///
/// Aucune route ne peut être ajoutée sans règle, et seul le câblage obtient un
/// [`Router`] : un oubli est une erreur de compilation.
///
/// ```
/// use imbolo_runtime::access::{Access, Routes};
///
/// let routes: Routes = Routes::new()
///     .get("/articles", Access::Public, async || "liste")
///     .post("/articles", Access::Role("redacteur"), async || "créé");
/// assert_eq!(routes.operations().len(), 2);
/// ```
///
/// ```compile_fail
/// use imbolo_runtime::access::Routes;
///
/// let routes: Routes = Routes::new().get("/articles", async || "liste");
/// ```
#[must_use]
pub struct Routes<S = ()> {
    pub(super) api: Router<S>,
    pages: Router<S>,
    document: Document,
}

impl<S: Clone + Send + Sync + 'static> Default for Routes<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: Clone + Send + Sync + 'static> Routes<S> {
    /// Commence une liste vide.
    pub fn new() -> Self {
        Self {
            api: Router::new(),
            pages: Router::new(),
            document: Document::default(),
        }
    }

    /// Ajoute une lecture.
    pub fn get<H: Handler<T, S>, T: 'static>(self, path: &str, access: Access, handler: H) -> Self {
        self.add(Method::GET, path, access, on(MethodFilter::GET, handler))
    }

    /// Ajoute une création ou une action.
    pub fn post<H: Handler<T, S>, T: 'static>(
        self,
        path: &str,
        access: Access,
        handler: H,
    ) -> Self {
        self.add(Method::POST, path, access, on(MethodFilter::POST, handler))
    }

    /// Ajoute un remplacement.
    pub fn put<H: Handler<T, S>, T: 'static>(self, path: &str, access: Access, handler: H) -> Self {
        self.add(Method::PUT, path, access, on(MethodFilter::PUT, handler))
    }

    /// Ajoute une modification partielle.
    pub fn patch<H: Handler<T, S>, T: 'static>(
        self,
        path: &str,
        access: Access,
        handler: H,
    ) -> Self {
        self.add(
            Method::PATCH,
            path,
            access,
            on(MethodFilter::PATCH, handler),
        )
    }

    /// Ajoute une suppression.
    pub fn delete<H: Handler<T, S>, T: 'static>(
        self,
        path: &str,
        access: Access,
        handler: H,
    ) -> Self {
        self.add(
            Method::DELETE,
            path,
            access,
            on(MethodFilter::DELETE, handler),
        )
    }

    /// Ajoute une page HTML, absente de la documentation de l'API.
    pub fn page<H: Handler<T, S>, T: 'static>(
        self,
        path: &str,
        access: Access,
        handler: H,
    ) -> Self {
        self.attach(path, access, on(MethodFilter::GET, handler))
    }

    /// Ajoute le traitement d'un formulaire HTML, absent de la documentation de l'API.
    pub fn action<H: Handler<T, S>, T: 'static>(
        self,
        path: &str,
        access: Access,
        handler: H,
    ) -> Self {
        self.attach(path, access, on(MethodFilter::POST, handler))
    }

    /// Ajoute un fichier public, contenu dans le programme.
    ///
    /// Le navigateur le garde et demande seulement s'il a changé.
    pub fn asset(self, path: &str, content_type: &'static str, content: &'static str) -> Self {
        self.attach(path, Access::Public, asset(content_type, content))
    }

    /// Ajoute une connexion WebSocket, absente de la documentation de l'API.
    ///
    /// L'origine et la règle sont vérifiées avant l'ouverture.
    pub fn socket<H: Handler<T, S>, T: 'static>(
        self,
        path: &str,
        access: Access,
        handler: H,
    ) -> Self {
        self.attach(path, access, on(MethodFilter::GET, handler))
    }

    fn attach(mut self, path: &str, access: Access, route: MethodRouter<S>) -> Self {
        self.pages = self.pages.route(path, guarded(access, route));
        self
    }

    fn add(mut self, method: Method, path: &str, access: Access, route: MethodRouter<S>) -> Self {
        self.api = self.api.route(path, guarded(access, route));
        self.document
            .operations
            .push(Operation::new(method, path, access));
        self
    }

    /// Présente l'ensemble de ces routes en une phrase, dans la documentation.
    pub fn about(mut self, text: &str) -> Self {
        self.document.about = Some(text.to_owned());
        self
    }

    /// Donne un titre court à la dernière route ajoutée.
    pub fn summary(mut self, text: &str) -> Self {
        self.document.summary(text);
        self
    }

    /// Explique la dernière route ajoutée. Le texte accepte le Markdown.
    pub fn description(mut self, text: &str) -> Self {
        self.document.description(text);
        self
    }

    /// Décrit les paramètres placés après `?` de la dernière route ajoutée.
    pub fn parameters<P: IntoParams>(mut self) -> Self {
        self.document.parameters::<P>();
        self
    }

    /// Décrit le contenu reçu par la dernière route ajoutée.
    pub fn accepts<B: ToSchema>(mut self) -> Self {
        self.document.accepts::<B>();
        self
    }

    pub(crate) fn accepts_file(mut self) -> Self {
        self.document.accepts_file();
        self
    }

    pub(crate) fn returns_file(mut self) -> Self {
        self.document.returns_file();
        self
    }

    /// Décrit la réponse de la dernière route ajoutée.
    pub fn returns<B: ToSchema>(mut self, status: StatusCode) -> Self {
        self.document.returns::<B>(status, false);
        self
    }

    /// Décrit une réponse qui contient une liste.
    pub fn returns_list<B: ToSchema>(mut self, status: StatusCode) -> Self {
        self.document.returns::<B>(status, true);
        self
    }

    /// Indique que la dernière route annonce le [nombre total](crate::page::Total) d'éléments.
    pub fn counted(mut self) -> Self {
        self.document.counted();
        self
    }

    /// Décrit une réponse sans contenu.
    pub fn answers(mut self, status: StatusCode) -> Self {
        self.document.answers(status, None);
        self
    }

    /// Place des routes sous un préfixe.
    pub fn nest(mut self, prefix: &str, routes: Self) -> Self {
        self.api = self.api.nest(prefix, routes.api);
        self.pages = self.pages.nest(prefix, routes.pages);
        self.document.extend(prefix, routes.document);
        self
    }

    /// Réunit deux listes.
    pub fn merge(mut self, routes: Self) -> Self {
        self.api = self.api.merge(routes.api);
        self.pages = self.pages.merge(routes.pages);
        self.document.extend("", routes.document);
        self
    }

    /// Fournit l'état attendu par les fonctions HTTP.
    pub fn with_state<S2>(self, state: S) -> Routes<S2> {
        Routes {
            api: self.api.with_state(state.clone()),
            pages: self.pages.with_state(state),
            document: self.document,
        }
    }

    /// Description des routes, pour la documentation.
    #[must_use]
    pub fn document(&self) -> Document {
        self.document.clone()
    }

    /// URL déclarées, dans l'ordre d'ajout, sans [`API_PREFIX`].
    #[must_use]
    pub fn operations(&self) -> &[Operation] {
        &self.document.operations
    }
}

impl Routes {
    /// Assemble les routes. Appelé par le câblage généré.
    pub fn into_router(self, guard: Guard) -> Router {
        let router = Router::new().nest(API_PREFIX, self.api);
        router.merge(self.pages).layer(Extension(guard))
    }
}

fn guarded<S: Clone + Send + Sync + 'static>(
    access: Access,
    route: MethodRouter<S>,
) -> MethodRouter<S> {
    route.route_layer(middleware::from_fn_with_state(access, enforce))
}

fn asset<S: Clone + Send + Sync + 'static>(
    content_type: &'static str,
    content: &'static str,
) -> MethodRouter<S> {
    let mut hasher = DefaultHasher::new();
    content.hash(&mut hasher);
    let tag = format!("\"{:x}\"", hasher.finish());
    let handler = move |headers: HeaderMap| async move {
        let known = headers.get(header::IF_NONE_MATCH);
        let is_known = known.is_some_and(|known| known.as_bytes() == tag.as_bytes());
        let caching = [
            (header::CACHE_CONTROL, "no-cache".to_owned()),
            (header::ETAG, tag),
        ];
        if is_known {
            return (StatusCode::NOT_MODIFIED, caching).into_response();
        }
        (caching, [(header::CONTENT_TYPE, content_type)], content).into_response()
    };
    on(MethodFilter::GET, handler)
}
