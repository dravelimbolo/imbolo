//! Mesures d'un processus, au format texte de Prometheus.
//!
//! Elles ont leur propre adresse, jamais ouverte par défaut.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::Router;
use axum::extract::{MatchedPath, Request, State};
use axum::http::{Method, header};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::get;

/// Variable qui fixe l'adresse des mesures. Sans elle, rien n'est mesuré.
pub const METRICS_ADDRESS_VARIABLE: &str = "FW_METRICS_ADDRESS";

const NAME: &str = "http_request_duration_seconds";
const FORMAT: &str = "text/plain; version=0.0.4; charset=utf-8";
/// Durées qui séparent les groupes, en secondes. Une demande est arrêtée après 30 s par défaut.
const BOUNDS: [f64; 11] = [
    0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0,
];
/// Route des adresses inconnues : une par adresse remplirait la mémoire.
const NO_ROUTE: &str = "inconnue";

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    route: String,
    method: &'static str,
    status: u16,
}

#[derive(Default)]
struct Series {
    /// Nombre de demandes de chaque groupe, sans celles des groupes plus courts.
    groups: [u64; BOUNDS.len()],
    count: u64,
    seconds: f64,
}

impl Series {
    fn add(&mut self, duration: Duration) {
        let seconds = duration.as_secs_f64();
        if let Some(group) = BOUNDS.iter().position(|bound| seconds <= *bound) {
            self.groups[group] += 1;
        }
        self.count += 1;
        self.seconds += seconds;
    }
}

/// Nombre et durée des demandes depuis le démarrage.
#[derive(Clone, Default)]
pub(crate) struct Metrics(Arc<Mutex<BTreeMap<Key, Series>>>);

impl Metrics {
    /// Mesure chaque demande de ce routeur, refus compris.
    pub fn watch(&self, router: Router) -> Router {
        router.layer(middleware::from_fn_with_state(self.clone(), measure))
    }

    /// Adresse `/metrics`, à servir à part.
    pub fn router(self) -> Router {
        let page =
            async |State(metrics): State<Self>| ([(header::CONTENT_TYPE, FORMAT)], metrics.text());
        Router::new().route("/metrics", get(page)).with_state(self)
    }

    fn add(&self, key: Key, duration: Duration) {
        let mut series = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        series.entry(key).or_default().add(duration);
    }

    fn text(&self) -> String {
        let mut text = format!(
            "# HELP {NAME} Durée des demandes, par route, méthode et statut.\n# TYPE {NAME} histogram\n"
        );
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        for (key, series) in &*all {
            let labels = format!(
                "route=\"{}\",method=\"{}\",status=\"{}\"",
                escaped(&key.route),
                key.method,
                key.status
            );
            write_series(&mut text, &labels, series);
        }
        text
    }
}

/// Écrire dans un texte n'échoue jamais.
fn write_series(text: &mut String, labels: &str, series: &Series) {
    let mut total = 0;
    for (bound, count) in BOUNDS.iter().zip(series.groups) {
        total += count;
        let _ = writeln!(text, "{NAME}_bucket{{{labels},le=\"{bound}\"}} {total}");
    }
    let Series { count, seconds, .. } = series;
    let _ = writeln!(text, "{NAME}_bucket{{{labels},le=\"+Inf\"}} {count}");
    let _ = writeln!(text, "{NAME}_sum{{{labels}}} {seconds}");
    let _ = writeln!(text, "{NAME}_count{{{labels}}} {count}");
}

fn escaped(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

/// Un client peut inventer des méthodes : elles sont comptées ensemble.
fn known(method: &Method) -> &'static str {
    let known = [
        "GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS", "CONNECT", "TRACE",
    ];
    let found = known.into_iter().find(|name| *name == method.as_str());
    found.unwrap_or("AUTRE")
}

async fn measure(State(metrics): State<Metrics>, request: Request, next: Next) -> Response {
    // `/produits/{id}`, et non `/produits/12` : une adresse peut aussi contenir un secret.
    let route = request.extensions().get::<MatchedPath>();
    let route = route.map_or(NO_ROUTE, MatchedPath::as_str).to_owned();
    let method = known(request.method());
    let start = Instant::now();
    let response = next.run(request).await;
    let status = response.status().as_u16();
    let key = Key {
        route,
        method,
        status,
    };
    metrics.add(key, start.elapsed());
    response
}

#[cfg(test)]
mod tests {
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    use super::*;

    async fn send(router: &Router, method: &str, path: &str) -> (StatusCode, String) {
        let request = Request::builder().method(method).uri(path);
        let request = request.body(Body::empty()).unwrap();
        let response = router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, String::from_utf8(body.to_vec()).unwrap())
    }

    #[tokio::test]
    async fn regroupe_les_demandes_par_route() {
        let metrics = Metrics::default();
        let produits = Router::new().route("/produits/{id}", get(|| async { "ok" }));
        let module = Router::new().route("/{*reste}", get(|| async { "relayé" }));
        let router = metrics.watch(produits.nest("/commandes", module));
        // Comme dans un processus réel, derrière la sonde.
        let router = Router::new().fallback_service(router);
        send(&router, "GET", "/produits/1?jeton=secret").await;
        send(&router, "GET", "/produits/2").await;
        send(&router, "GET", "/commandes/8/lignes").await;
        send(&router, "GET", "/absente/1").await;
        send(&router, "GET", "/absente/2").await;
        send(&router, "INVENTEE", "/produits/1").await;

        assert_eq!(send(&router, "GET", "/metrics").await.0, 404);
        let (status, text) = send(&metrics.router(), "GET", "/metrics").await;
        assert_eq!(status, 200);
        for (route, method, status, count) in [
            ("/produits/{id}", "GET", 200, 2),
            ("/commandes/{*reste}", "GET", 200, 1),
            // Les deux adresses absentes, puis /metrics.
            ("inconnue", "GET", 404, 3),
            ("/produits/{id}", "AUTRE", 405, 1),
        ] {
            let line = format!(
                "{NAME}_count{{route=\"{route}\",method=\"{method}\",status=\"{status}\"}} {count}\n"
            );
            assert!(text.contains(&line), "{line}{text}");
        }
        assert_eq!(text.matches("_count{").count(), 4, "{text}");
        for secret in ["jeton", "secret", "/produits/1", "INVENTEE"] {
            assert!(!text.contains(secret), "{secret} : {text}");
        }
    }

    #[test]
    fn cumule_les_durees() {
        let metrics = Metrics::default();
        for milliseconds in [3, 80, 20_000] {
            let key = Key {
                route: "/a\"b".to_owned(),
                method: "GET",
                status: 200,
            };
            metrics.add(key, Duration::from_millis(milliseconds));
        }
        let text = metrics.text();
        let labels = "route=\"/a\\\"b\",method=\"GET\",status=\"200\"";
        for (bound, count) in [
            ("0.005", 1),
            ("0.05", 1),
            ("0.1", 2),
            ("10", 2),
            ("+Inf", 3),
        ] {
            let line = format!("{NAME}_bucket{{{labels},le=\"{bound}\"}} {count}\n");
            assert!(text.contains(&line), "{line}{text}");
        }
        assert!(text.contains(&format!("{NAME}_sum{{{labels}}} 20.083")));
    }
}
