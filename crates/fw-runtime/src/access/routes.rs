//! Routes d'un module, chacune avec sa règle d'accès.

use axum::handler::Handler;
use axum::http::{Method, StatusCode};
use axum::routing::{MethodFilter, MethodRouter, on};
use axum::{Extension, Router, middleware};
use utoipa::{IntoParams, ToSchema};

use super::Access;
use super::guard::{Guard, enforce};
use crate::documentation::{Document, Operation};

/// Routes d'un module.
///
/// Aucune route ne peut être ajoutée sans règle, et seul le câblage obtient un
/// [`Router`] : un oubli est une erreur de compilation.
///
/// ```
/// use fw_runtime::access::{Access, Routes};
///
/// let routes: Routes = Routes::new()
///     .get("/articles", Access::Public, async || "liste")
///     .post("/articles", Access::Role("redacteur"), async || "créé");
/// assert_eq!(routes.operations().len(), 2);
/// ```
///
/// ```compile_fail
/// use fw_runtime::access::Routes;
///
/// let routes: Routes = Routes::new().get("/articles", async || "liste");
/// ```
#[must_use]
pub struct Routes<S = ()> {
    pub(super) router: Router<S>,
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
            router: Router::new(),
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

    fn add(mut self, method: Method, path: &str, access: Access, route: MethodRouter<S>) -> Self {
        let route = route.route_layer(middleware::from_fn_with_state(access, enforce));
        self.router = self.router.route(path, route);
        self.document
            .operations
            .push(Operation::new(method, path, access));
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

    /// Décrit une réponse sans contenu.
    pub fn answers(mut self, status: StatusCode) -> Self {
        self.document.answers(status, None);
        self
    }

    /// Place des routes sous un préfixe.
    pub fn nest(mut self, prefix: &str, routes: Self) -> Self {
        self.router = self.router.nest(prefix, routes.router);
        self.document.extend(prefix, routes.document);
        self
    }

    /// Réunit deux listes.
    pub fn merge(mut self, routes: Self) -> Self {
        self.router = self.router.merge(routes.router);
        self.document.extend("", routes.document);
        self
    }

    /// Fournit l'état attendu par les fonctions HTTP.
    pub fn with_state<S2>(self, state: S) -> Routes<S2> {
        Routes {
            router: self.router.with_state(state),
            document: self.document,
        }
    }

    /// Description des routes, pour la documentation.
    #[must_use]
    pub fn document(&self) -> Document {
        self.document.clone()
    }

    /// URL déclarées, dans l'ordre d'ajout.
    #[must_use]
    pub fn operations(&self) -> &[Operation] {
        &self.document.operations
    }
}

impl Routes {
    /// Assemble les routes. Appelé par le câblage généré.
    pub fn into_router(self, guard: Guard) -> Router {
        self.router.layer(Extension(guard))
    }
}
