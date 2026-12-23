use axum::body::Body;
use axum::http::StatusCode;
use serde::Deserialize;

use super::*;

#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Product {
    name: String,
    price: i64,
    active: bool,
    note: Option<i64>,
    tags: Option<Vec<String>>,
}

async fn read(content_type: &str, body: &str) -> std::result::Result<Product, (StatusCode, Value)> {
    let request = Request::post("/").header("content-type", content_type);
    let request = request.body(Body::from(body.to_owned())).unwrap();
    match Input::<Product>::from_request(request, &()).await {
        Ok(Input(product)) => Ok(product),
        Err(response) => {
            let status = response.status();
            let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await;
            Err((status, serde_json::from_slice(&bytes.unwrap()).unwrap()))
        }
    }
}

const JSON: &str = "application/json; charset=utf-8";
const FORM: &str = "application/x-www-form-urlencoded";

fn product() -> Product {
    Product {
        name: "12".to_owned(),
        price: 5,
        active: true,
        note: None,
        tags: None,
    }
}

#[tokio::test]
async fn lit_du_json_et_un_formulaire() {
    let json = read(JSON, r#"{"name":"12","price":5,"active":true}"#).await;
    assert_eq!(json, Ok(product()));
    // Un texte qui ressemble à un nombre reste un texte.
    let form = read(FORM, "name=12&price=5&active=on&note=").await;
    assert_eq!(form, Ok(product()));
    let unchecked = read(FORM, "name=12&price=5&note=3").await.unwrap();
    assert_eq!((unchecked.active, unchecked.note), (false, Some(3)));
}

#[tokio::test]
async fn rend_toutes_les_erreurs_ensemble() {
    let (status, body) = read(JSON, r#"{"price":"x","active":1,"tags":[2],"autre":1}"#)
        .await
        .unwrap_err();
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let expected = serde_json::json!({
        "active": "valeur incorrecte",
        "autre": "champ inconnu",
        "name": "est obligatoire",
        "price": "valeur incorrecte",
        "tags": "valeur incorrecte",
    });
    assert_eq!(body["fields"], expected, "{body}");
    let (_, body) = read(FORM, "price=x&note=y&tags=[1]").await.unwrap_err();
    let fields = body["fields"].as_object().unwrap();
    assert!(
        ["note", "price", "tags"]
            .iter()
            .all(|name| fields.contains_key(*name)),
        "{body}"
    );
    assert!(!fields.contains_key("active"), "{body}");
}

#[tokio::test]
async fn refuse_un_corps_illisible() {
    for (content_type, body) in [(JSON, "{"), (JSON, "[]"), ("text/plain", "{}"), ("", "{}")] {
        let (status, body) = read(content_type, body).await.unwrap_err();
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(body.get("fields").is_none(), "{body}");
    }
}

#[derive(Debug, PartialEq, Deserialize)]
struct Article {
    title: String,
    summary: Option<String>,
    price: i64,
    visible: bool,
}

async fn form(body: &str) -> Form<Article> {
    let request = Request::post("/").header("content-type", FORM);
    let request = request.body(Body::from(body.to_owned())).unwrap();
    let form = Form::<Article>::from_request(request, &()).await;
    form.unwrap_or_else(|response| panic!("{}", response.status()))
}

#[tokio::test]
async fn garde_la_saisie_refusee() {
    let Form { state, content } = form("title=Table&price=douze&visible=on").await;
    assert_eq!(content.unwrap_err().kind, ErrorKind::Invalid);
    assert_eq!((state.value("price"), state.value("absent")), ("douze", ""));
    assert_eq!(state.error("price"), "valeur incorrecte");
    assert_eq!(state.error("title"), "");
    assert!(state.is_checked("visible"));
    assert_eq!(state.message(), "certains champs sont incorrects");
    let blank = form("title=&price=").await;
    assert_eq!(blank.state.error("price"), "est obligatoire");
}

#[tokio::test]
async fn un_texte_facultatif_vide_est_absent() {
    let Form { state, content } = form("title=&summary=&price=1").await;
    let expected = Article {
        title: String::new(),
        summary: None,
        price: 1,
        visible: false,
    };
    assert_eq!(content, Ok(expected));
    assert_eq!(state.message(), "");
}

#[tokio::test]
async fn une_page_n_accepte_pas_de_json() {
    let request = Request::post("/").header("content-type", JSON);
    let request = request.body(Body::from("{}")).unwrap();
    let refused = Form::<Article>::from_request(request, &()).await;
    assert_eq!(
        refused.err().map(|response| response.status()),
        Some(StatusCode::UNPROCESSABLE_ENTITY)
    );
}
