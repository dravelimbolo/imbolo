use axum::http::StatusCode;
use serde_json::json;
use utoipa::{IntoParams, ToSchema};

use super::document::{Document, finish};
use super::schemas::unite;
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
    assert_eq!(items["$ref"], "#/components/schemas/AItem");
    assert_eq!(list["operationId"], "get_a");
    let headers = &list["responses"]["200"]["headers"];
    assert_eq!(headers["x-total-count"]["schema"]["type"], "integer");
    assert_eq!(list["parameters"][0]["name"], "page");
    assert_eq!(list["parameters"][0]["in"], "query");
    assert!(list.get("security").is_none());
}

#[test]
fn distingue_deux_types_du_meme_nom() {
    let document = routes().document().to_openapi();
    // Deux types différents portent le même nom : chacun prend celui de son module.
    let update = &document["paths"]["/b/{id}"]["put"];
    let body = &update["requestBody"]["content"]["application/json"]["schema"];
    assert_eq!(body["$ref"], "#/components/schemas/BItem");
    assert_eq!(update["operationId"], "put_b_by_id");
    assert_eq!(update["parameters"][0]["name"], "id");
    assert_eq!(update["security"], json!([{ "session": [] }]));
    for status in ["401", "403", "404", "422", "default"] {
        assert!(update["responses"].get(status).is_some(), "{status}");
    }
    let schemas = &document["components"]["schemas"];
    assert!(schemas["AItem"]["properties"].get("name").is_some());
    assert!(schemas["BItem"]["properties"].get("parent").is_some());
    assert!(schemas.get("Child").is_some());
}

fn module(prefix: &str, routes: Routes) -> Document {
    Routes::<()>::new().nest(prefix, routes).document()
}

fn first_module() -> Routes {
    Routes::new()
        .get("/x", Access::Public, async || {})
        .returns::<first::Item>(StatusCode::OK)
}

fn second_module() -> Routes {
    Routes::new()
        .get("/y", Access::Public, async || {})
        .returns::<Item>(StatusCode::OK)
}

/// Un client déjà généré reste valable : ni l'ordre ni la répartition ne changent les noms.
#[test]
fn une_extraction_ne_change_pas_la_description() {
    let whole = Routes::<()>::new()
        .nest("/a", first_module())
        .nest("/b", second_module());
    let expected = whole.document().to_openapi();
    let reversed = Routes::<()>::new()
        .nest("/b", second_module())
        .nest("/a", first_module());
    assert_eq!(reversed.document().to_openapi(), expected);

    for (application, service) in [
        (module("/a", first_module()), module("/b", second_module())),
        (module("/b", second_module()), module("/a", first_module())),
    ] {
        let mut document = application.to_qualified();
        unite(&mut document, service.to_qualified());
        finish(&mut document);
        assert_eq!(document, expected);
    }
}

#[test]
fn partage_un_type_identique_et_ecrit_les_types_simples_sur_place() {
    let text = Routes::new()
        .get("/z", Access::Public, async || {})
        .returns::<String>(StatusCode::OK);
    let routes = Routes::<()>::new()
        .nest("/a", second_module())
        .nest("/b", second_module())
        .nest("/c", text);
    let document = routes.document().to_openapi();
    let names: Vec<_> = document["components"]["schemas"]
        .as_object()
        .unwrap()
        .keys()
        .collect();
    assert_eq!(names, ["Child", "Erreur", "Item"]);
    let response = &document["paths"]["/c/z"]["get"]["responses"]["200"];
    let schema = &response["content"]["application/json"]["schema"];
    assert_eq!(schema, &json!({ "type": "string" }));
}

/// Ce qu'une personne lit dans Swagger avant d'essayer une URL.
#[test]
fn presente_la_version_les_groupes_et_les_titres() {
    let routes = Routes::<()>::new()
        .get("/", Access::Role("admin"), async || {})
        .summary("Articles : lister")
        .description("Du plus récent au plus ancien.")
        .about("Articles en vente");
    let document = Routes::<()>::new().nest("/articles", routes).document();
    let document = document.to_openapi();
    assert_eq!(document["servers"][0]["url"], "/api/v1");
    let tags = &document["tags"];
    let expected = json!({ "name": "articles", "description": "Articles en vente" });
    assert_eq!(tags[0], expected);
    assert_eq!(tags[1]["name"], "surveillance");
    let list = &document["paths"]["/articles"]["get"];
    assert_eq!(list["summary"], "Articles : lister");
    let expected = "Du plus récent au plus ancien.\n\nAccès : rôle admin";
    assert_eq!(list["description"], expected);
    // La sonde garde son adresse quelle que soit la version.
    assert_eq!(document["paths"]["/health"]["servers"][0]["url"], "/");
}
