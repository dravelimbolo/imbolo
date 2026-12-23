//! Routes d'un module, chacune avec sa règle d'accès.

use axum::handler::Handler;
use axum::http::Method;
use axum::routing::{MethodFilter, MethodRouter, on};
use axum::{Extension, Router, middleware};

use super::Access;
use super::guard::{Guard, enforce};

/// Description d'une URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    /// Méthode HTTP.
    pub method: Method,
    /// Chemin complet, préfixes compris.
    pub path: String,
    /// Règle appliquée.
    pub access: Access,
}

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
    operations: Vec<Operation>,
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
            operations: Vec::new(),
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
        self.operations.push(Operation {
            method,
            path: path.to_owned(),
            access,
        });
        self
    }

    /// Place des routes sous un préfixe.
    pub fn nest(mut self, prefix: &str, routes: Self) -> Self {
        self.router = self.router.nest(prefix, routes.router);
        let operations = routes.operations.into_iter().map(|operation| Operation {
            // Axum sert la racine d'un préfixe sans barre finale.
            path: format!("{prefix}{}", operation.path.trim_end_matches('/')),
            ..operation
        });
        self.operations.extend(operations);
        self
    }

    /// Réunit deux listes.
    pub fn merge(mut self, routes: Self) -> Self {
        self.router = self.router.merge(routes.router);
        self.operations.extend(routes.operations);
        self
    }

    /// Fournit l'état attendu par les fonctions HTTP.
    pub fn with_state<S2>(self, state: S) -> Routes<S2> {
        Routes {
            router: self.router.with_state(state),
            operations: self.operations,
        }
    }

    /// URL déclarées, dans l'ordre d'ajout.
    #[must_use]
    pub fn operations(&self) -> &[Operation] {
        &self.operations
    }
}

impl Routes {
    /// Assemble les routes. Appelé par le câblage généré.
    pub fn into_router(self, guard: Guard) -> Router {
        self.router.layer(Extension(guard))
    }
}
