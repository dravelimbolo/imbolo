use axum::body::Body;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::json;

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

#[derive(Debug, Deserialize)]
struct Meeting {
    day: crate::time::Date,
    start: crate::time::Instant,
    end: Option<crate::time::Instant>,
    title: String,
}

async fn meeting(content_type: &str, body: &str) -> std::result::Result<Meeting, Value> {
    let request = Request::post("/").header("content-type", content_type);
    let mut request = request.body(Body::from(body.to_owned())).unwrap();
    let zone = Zone::named("Europe/Paris").unwrap();
    request.extensions_mut().insert(zone);
    match Input::<Meeting>::from_request(request, &()).await {
        Ok(Input(meeting)) => Ok(meeting),
        Err(response) => {
            let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await;
            let error: Value = serde_json::from_slice(&bytes.unwrap()).unwrap();
            Err(error["fields"].clone())
        }
    }
}

#[tokio::test]
async fn lit_une_heure_dans_le_fuseau_des_pages() {
    // Un titre qui ressemble à une heure reste un texte.
    let form = "day=2026-07-14&start=2026-07-14T09%3A30&end=&title=2026-07-14T09%3A30";
    let read = meeting(FORM, form).await.unwrap();
    assert_eq!(read.day.to_string(), "2026-07-14");
    assert_eq!(read.start.to_string(), "2026-07-14T07:30:00Z");
    assert_eq!((read.end, &*read.title), (None, "2026-07-14T09:30"));

    let offset = "day=2026-07-14&start=2026-07-14T09%3A30Z&end=2026-12-23T09%3A30&title=a";
    let read = meeting(FORM, offset).await.unwrap();
    assert_eq!(read.start.to_string(), "2026-07-14T09:30:00Z");
    assert_eq!(read.end.unwrap().to_string(), "2026-12-23T08:30:00Z");
}

#[tokio::test]
async fn explique_une_date_refusee() {
    let instant = "heure sans fuseau, ou supprimée ou répétée par un changement d'heure ; écrire par exemple 2026-07-14T09:30:00+02:00";
    // L'API ne devine jamais le fuseau, et toutes les erreurs sont rendues.
    let json = r#"{"day":"14/07/2026","start":"2026-07-14T09:30","end":5,"title":2}"#;
    let expected = serde_json::json!({
        "day": "écrire une date comme 2026-07-14",
        "start": instant,
        "end": "valeur incorrecte",
        "title": "valeur incorrecte",
    });
    assert_eq!(meeting(JSON, json).await.unwrap_err(), expected);

    let form = "day=&start=2026-03-29T02%3A30&end=2026-10-25T02%3A30&title=a";
    let change = "cette heure est supprimée ou répétée par un changement d'heure";
    let expected = serde_json::json!({ "day": "est obligatoire", "start": change, "end": change });
    assert_eq!(meeting(FORM, form).await.unwrap_err(), expected);
}

#[derive(Debug, PartialEq, Deserialize)]
struct Search {
    #[serde(default)]
    page: u64,
    #[serde(default)]
    search: String,
    actif: Option<bool>,
    categorie_id: Option<i64>,
}

async fn criteria(query: &str) -> (FormState, Result<Search>) {
    let request = Request::get(format!("/?{query}"));
    let (mut parts, ()) = request.body(()).unwrap().into_parts();
    let read = Criteria::from_request_parts(&mut parts, &()).await.unwrap();
    (read.state, read.content)
}

#[tokio::test]
async fn lit_les_criteres_d_une_liste() {
    let expected = |page, search: &str, actif, categorie_id| {
        let search = search.to_owned();
        Ok(Search {
            page,
            search,
            actif,
            categorie_id,
        })
    };
    // Ce qu'un formulaire laissé vide envoie.
    let (_, empty) = criteria("search=&actif=&categorie_id=+&page=").await;
    assert_eq!(empty, expected(0, "", None, None));
    let (state, read) = criteria("search=12&actif=false&categorie_id=7&page=2").await;
    assert_eq!(read, expected(2, "12", Some(false), Some(7)));
    assert_eq!(
        (state.value("search"), state.value("actif")),
        ("12", "false")
    );

    let (_, refused) = criteria("actif=peut-etre&page=-1&autre=1").await;
    let fields: Vec<_> = refused.unwrap_err().fields.into_keys().collect();
    assert_eq!(fields, ["actif", "page"]);
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Labelled {
    name: String,
    label_ids: Vec<i64>,
}

#[tokio::test]
async fn reunit_les_cases_cochees() {
    for (body, expected) in [
        ("name=a", vec![]),
        ("name=a&label_ids=3", vec![3]),
        ("label_ids=3&name=a&label_ids=5&label_ids=9", vec![3, 5, 9]),
    ] {
        let request = Request::post("/").header("content-type", FORM);
        let request = request.body(Body::from(body)).unwrap();
        let form = Form::<Labelled>::from_request(request, &()).await.unwrap();
        assert_eq!(form.state.ids("label_ids"), expected);
        assert_eq!(form.content.unwrap().label_ids, expected);
    }
    let request = Request::post("/").header("content-type", FORM);
    let request = request
        .body(Body::from("name=a&name=b&label_ids=x"))
        .unwrap();
    let form = Form::<Labelled>::from_request(request, &()).await.unwrap();
    assert_eq!(form.state.value("name"), "b");
    let error = form.content.unwrap_err();
    assert_eq!(error.fields["label_ids"], "valeur incorrecte");
}

#[tokio::test]
async fn lit_vite_un_formulaire_demesure() {
    let started = std::time::Instant::now();
    // Chacun de ces corps occupait un cœur pendant plusieurs secondes.
    let repeated = vec!["a=1"; 1_999].join("&");
    let blank: Vec<_> = (0..1_990).map(|index| format!("{index}=")).collect();
    let blank = format!("title=a&summary=&price=1&{}", blank.join("&"));
    let read = form(&blank).await.content.unwrap();
    assert_eq!((read.title.as_str(), read.summary), ("a", None));
    assert!(form(&repeated).await.content.is_err());
    let unknown: Map<_, _> = (0..60_000).map(|i| (format!("k{i}"), json!(1))).collect();
    assert!(read_json(&unknown).await.is_err());
    assert!(started.elapsed() < std::time::Duration::from_secs(5));

    let request = Request::post("/").header("content-type", FORM);
    let request = request
        .body(Body::from(vec!["a=1"; 250_000].join("&")))
        .unwrap();
    let refused = Form::<Article>::from_request(request, &()).await;
    let status = refused.err().map(|response| response.status());
    assert_eq!(status, Some(StatusCode::UNPROCESSABLE_ENTITY));
}

async fn read_json(
    object: &Map<String, Value>,
) -> std::result::Result<Product, (StatusCode, Value)> {
    read(JSON, &serde_json::to_string(object).unwrap()).await
}

#[tokio::test]
async fn refuse_un_caractere_nul() {
    let refused = "caractère interdit";
    let (_, body) = read(FORM, "name=a%00&price=1").await.unwrap_err();
    assert_eq!(body["fields"], json!({ "name": refused }));
    let json = r#"{"name":"a","price":1,"active":true,"tags":["\u0000"]}"#;
    let (_, body) = read(JSON, json).await.unwrap_err();
    assert_eq!(body["fields"], json!({ "tags": refused }));
    assert!(criteria("search=%00").await.1.is_err());
}
