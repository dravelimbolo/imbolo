//! Nombre total d'éléments, annoncé par une liste.

use axum::http::HeaderName;
use axum::response::{IntoResponseParts, ResponseParts};

/// Nombre total d'éléments d'une liste rendue par pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Total(pub u64);

impl Total {
    pub(crate) const HEADER: HeaderName = HeaderName::from_static("x-total-count");
}

impl IntoResponseParts for Total {
    type Error = std::convert::Infallible;

    fn into_response_parts(
        self,
        mut parts: ResponseParts,
    ) -> std::result::Result<ResponseParts, Self::Error> {
        parts.headers_mut().insert(Self::HEADER, self.0.into());
        Ok(parts)
    }
}
