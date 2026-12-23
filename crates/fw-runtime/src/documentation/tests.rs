use axum::http::StatusCode;
use serde_json::json;
use utoipa::{IntoParams, ToSchema};

use super::document::merge;
use crate::access::{Access, Routes};

mod first {
    #[derive(utoipa::ToSchema)]
    pub struct Item {
        #[allow(dead_code)]
        pub name: String,
    }
}

#[derive(ToSchema)]
struct Item {
    #[allow(dead_code)]
    parent: Option<Child>,
}

#[derive(ToSchema)]
struct Child {
    #[allow(dead_code)]
    id: i64,
}

#[derive(IntoParams)]
struct Page {
    #[allow(dead_code)]
    page: Option<u64>,
}

fn routes() -> Routes {
    let first = Routes::new()
        .get("/", Access::Public, async || {})
        .parameters::<Page>()
        .returns_list::<first::Item>(StatusCode::OK)
        .counted();
    let second = Routes::new()
        .put("/{id}", Access::Role("admin"), async || {})
        .accepts::<Item>()
        .returns::<Item>(StatusCode::OK);
    Routes::new().nest("/a", first).nest("/b", second)
}

#[test]
fn decrit_chaque_url() {
    let document = routes().document().to_openapi();
    let list = &document["paths"]["/a"]["get"];
    let items = &list["responses"]["200"]["content"]["application/json"]["schema"]["items"];
    assert_eq!(items["$ref"], "#/components/schemas/Item");
    let headers = &list["responses"]["200"]["headers"];
    assert_eq!(headers["x-total-count"]["schema"]["type"], "integer");
    assert_eq!(list["parameters"][0]["name"], "page");
    assert_eq!(list["parameters"][0]["in"], "query");
    assert!(list.get("security").is_none());

    // Deux types différents portent le même nom : le second est renommé partout.
    let update = &document["paths"]["/b/{id}"]["put"];
    let body = &update["requestBody"]["content"]["application/json"]["schema"];
    assert_eq!(body["$ref"], "#/components/schemas/Item2");
    assert_eq!(update["parameters"][0]["name"], "id");
    assert_eq!(update["security"], json!([{ "session": [] }]));
    for status in ["401", "403", "404", "422"] {
        assert!(update["responses"].get(status).is_some(), "{status}");
    }
    let schemas = &document["components"]["schemas"];
    assert!(schemas["Item"]["properties"].get("name").is_some());
    assert!(schemas["Item2"]["properties"].get("parent").is_some());
    assert!(schemas.get("Child").is_some());
}

#[test]
fn reunit_le_document_d_un_service() {
    let mut document = Routes::<()>::new()
        .get("/x", Access::Public, async || {})
        .returns::<first::Item>(StatusCode::OK)
        .document()
        .to_openapi();
    let service = Routes::<()>::new()
        .get("/y", Access::Public, async || {})
        .returns::<Item>(StatusCode::OK)
        .document()
        .to_openapi();
    merge(&mut document, service);
    let schema = |path: &str| {
        let response = &document["paths"][path]["get"]["responses"]["200"];
        response["content"]["application/json"]["schema"]["$ref"].clone()
    };
    assert_eq!(schema("/x"), "#/components/schemas/Item");
    assert_eq!(schema("/y"), "#/components/schemas/Item2");
    assert!(document["components"]["schemas"].get("Child").is_some());
}
