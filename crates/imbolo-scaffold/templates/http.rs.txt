//! Tests publics, valables quelle que soit l'architecture.

mod support;

use support::App;

#[tokio::test]
async fn l_application_repond() {
    let app = App::start();
    assert_eq!(app.get("/sante").await, (200, "ok".into()));
}
