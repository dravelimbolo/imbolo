//! L'espace d'administration devant une API en mémoire.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use axum::body::{Body, Bytes, to_bytes};
use axum::extract::{Json, Query, State};
use axum::http::{Request, StatusCode, header};
use axum::response::IntoResponse;
use axum::{Form, Router};
use imbolo_admin::{Field, Icon, Kind, Resource, Rules, Settings};
use imbolo_runtime::access::cookie::SESSION;
use imbolo_runtime::access::{Access, Guard, Identity, Routes};
use imbolo_runtime::input::Path;
use imbolo_runtime::page::Site;
use imbolo_runtime::{Error, ErrorKind};
use serde_json::{Value, json};
use tower::ServiceExt;

const LIST: &str = "/administration/magasin/lampes";
const ITEM: &str = "/administration/magasin/lampes/1";
const READ: Access = Access::Permission("magasin.lampes.voir");
const WRITE: Access = Access::Permission("magasin.lampes.modifier");

const RESOURCES: &[Resource] = &[
    resource(
        "magasin.lampes",
        LIST,
        "/magasin/lampes",
        &[NAME, STATE, TAGS, PHOTO],
    ),
    // Un type écrit à la main ne peut pas donner un formulaire.
    resource(
        "magasin.formes",
        "/administration/magasin/formes",
        "/magasin/lampes",
        &[NAME, SHAPE],
    ),
    // Le service qui répond à cette adresse est arrêté.
    resource(
        "magasin.pannes",
        "/administration/magasin/pannes",
        "/magasin/pannes",
        &[NAME],
    ),
];
const NAME: Field = field("nom", "Nom", Kind::Text);
const STATE: Field = field("etat", "État", Kind::Choice(&["neuf", "use"]));
const TAGS: Field = field("etiquettes_ids", "Étiquettes", Kind::Links("etiquettes"));
const PHOTO: Field = field("photo", "Photo", Kind::File);
const SHAPE: Field = field("forme", "Forme", Kind::Unknown);

const fn field(name: &'static str, label: &'static str, kind: Kind) -> Field {
    Field {
        name,
        label,
        hint: "",
        initial: "",
        kind,
        is_required: true,
        minimum: None,
        maximum: None,
    }
}

const fn resource(
    name: &'static str,
    page: &'static str,
    api: &'static str,
    fields: &'static [Field],
) -> Resource {
    Resource {
        name,
        group: "Magasin",
        title: "Lampes",
        page,
        api,
        access: Rules {
            read: READ,
            create: WRITE,
            update: WRITE,
            delete: WRITE,
        },
        fields,
        sorts: &["nom"],
        criteria: &["search"],
    }
}

/// L'API ne propose qu'une partie des étiquettes, sauf celle demandée.
async fn tags(Query(asked): Query<BTreeMap<String, i64>>) -> Json<Value> {
    let mut tags = vec![json!({ "id": 1, "label": "Côte" })];
    if asked.get("current") == Some(&2) {
        tags.push(json!({ "id": 2, "label": "Mer" }));
    }
    Json(json!(tags))
}

/// Accepte seulement une image, comme le contrôle d'un vrai projet.
async fn store(State(lamp): State<Lamp>, body: Bytes) -> Result<StatusCode, Error> {
    if !body.starts_with(b"image") {
        return Err(Error::new(ErrorKind::Invalid, "type de fichier refusé"));
    }
    lamp.lock().unwrap()["photo"] =
        json!({ "name": "a.png", "media_type": "image/png", "size": body.len() });
    Ok(StatusCode::NO_CONTENT)
}

async fn discard(State(lamp): State<Lamp>) -> StatusCode {
    lamp.lock().unwrap()["photo"] = Value::Null;
    StatusCode::NO_CONTENT
}

type Lamp = Arc<Mutex<Value>>;

async fn update(
    State(lamp): State<Lamp>,
    Path(_): Path<i64>,
    Form(form): Form<BTreeMap<String, String>>,
) -> Result<Json<Value>, Error> {
    if form["nom"].is_empty() {
        return Err(Error::invalid_fields([(
            "nom",
            "est obligatoire".to_owned(),
        )]));
    }
    let mut saved = lamp.lock().unwrap();
    saved["nom"] = json!(form["nom"]);
    saved["etat"] = json!(form["etat"]);
    Ok(Json(saved.clone()))
}

/// Le seul compte de l'essai. Sa session est la liste de ses droits.
fn account() -> Routes {
    let sign_in = async |Form(form): Form<BTreeMap<String, String>>| {
        if form["password"] != "bon" || form.contains_key("suite") {
            let error = Error::new(
                ErrorKind::Unauthenticated,
                "adresse ou mot de passe incorrect",
            );
            return error.into_response();
        }
        (
            [(header::SET_COOKIE, SESSION.open(READER, 60).unwrap())],
            "{}",
        )
            .into_response()
    };
    let sign_out = async || {
        let cookies = [(header::SET_COOKIE, SESSION.close().unwrap())];
        (StatusCode::NO_CONTENT, cookies)
    };
    Routes::new()
        .post("/auth/connexion", Access::Public, sign_in)
        .post("/auth/deconnexion", Access::Public, sign_out)
}

fn application() -> (Router, Lamp) {
    application_with(RESOURCES)
}

/// Application où la session est la liste des droits de la personne.
fn application_with(resources: &'static [Resource]) -> (Router, Lamp) {
    let lamp = Arc::new(Mutex::new(json!({
        "id": 1, "nom": "Phare", "etat": "use",
        "etiquettes": ["Mer", "Côte"], "etiquettes_ids": [2, 1],
    })));
    let read = async |State(lamp): State<Lamp>, Path(id): Path<i64>| match id {
        1 => Ok(Json(lamp.lock().unwrap().clone())),
        _ => Err(Error::new(ErrorKind::NotFound, "lampe introuvable")),
    };
    let list = async |State(lamp): State<Lamp>| {
        let lamps = Json(json!([*lamp.lock().unwrap()]));
        ([("x-total-count", "1")], lamps).into_response()
    };
    let stopped = async || Error::new(ErrorKind::Unavailable, "service arrêté").into_response();
    let api = Routes::new()
        .get("/magasin/lampes", READ, list)
        .get("/magasin/lampes/choix/etiquettes_ids", READ, tags)
        .get("/magasin/lampes/{id}", READ, read)
        .put("/magasin/lampes/{id}", WRITE, update)
        .put("/magasin/lampes/{id}/fichiers/photo", WRITE, store)
        .delete("/magasin/lampes/{id}/fichiers/photo", WRITE, discard)
        .get("/magasin/pannes", READ, stopped)
        .with_state(Arc::clone(&lamp));
    let api = api.merge(account());
    let guard = Guard::new(|token: String| async move {
        Ok(Identity {
            id: 7,
            roles: Vec::new(),
            permissions: token.split('+').map(ToOwned::to_owned).collect(),
        })
    });
    let public = api.into_router(guard.clone());
    let settings = Settings::new()
        .title("Essai")
        .resource("magasin.lampes", |lampes| {
            lampes
                .icon(Icon::Package)
                .choice("etat", &[("use", "Usé")])
                .alert("etat", &["use"])
                .section("Images", &["photo"])
        });
    let site = Site::new(public.clone(), &[]);
    let space = imbolo_admin::router(site, "essai", resources, settings, guard);
    (public.merge(space), lamp)
}

const READER: &str = "administration.ouvrir+magasin.lampes.voir";
const WRITER: &str = "administration.ouvrir+magasin.lampes.voir+magasin.lampes.modifier";

async fn call(
    application: &Router,
    rights: &str,
    path: &str,
    form: Option<&str>,
) -> (StatusCode, String) {
    let method = if form.is_some() { "POST" } else { "GET" };
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, "essai.test")
        .header(header::ORIGIN, "https://essai.test")
        .header("sec-fetch-site", "same-origin")
        .header(header::COOKIE, format!("{}={rights}", SESSION.name()))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(form.unwrap_or_default().to_owned()))
        .unwrap();
    let response = application.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

/// Empreinte que porte le formulaire affiché.
fn fingerprint(page: &str) -> &str {
    let (_, after) = page.split_once("name=\"_empreinte\" value=\"").unwrap();
    after.split_once('"').unwrap().0
}

#[tokio::test]
async fn montre_les_mots_et_l_icone_choisis() {
    let (application, _) = application();
    let (status, page) = call(&application, READER, LIST, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(page.contains("Phare") && page.contains("Usé"));
    assert!(page.contains("icones.svg#package"));
    assert!(!page.contains("/ajouter"));
}

#[tokio::test]
async fn fait_ressortir_une_valeur_qui_attend() {
    let (application, lamp) = application();
    let (_, page) = call(&application, READER, LIST, None).await;
    assert_eq!(page.matches("class=\"attente\"").count(), 1);
    lamp.lock().unwrap()["etat"] = json!("neuf");
    let (_, page) = call(&application, READER, LIST, None).await;
    assert!(page.contains("Neuf") && !page.contains("class=\"attente\""));
}

#[tokio::test]
async fn la_liste_montre_l_image_jointe() {
    let (application, lamp) = application();
    let (_, page) = call(&application, READER, LIST, None).await;
    assert!(!page.contains("vignette"));
    lamp.lock().unwrap()["photo"] =
        json!({ "name": "a.png", "media_type": "image/png", "size": 5 });
    let (_, page) = call(&application, READER, LIST, None).await;
    assert!(page.contains("<img class=\"vignette\""));
}

#[tokio::test]
async fn seul_un_editeur_voit_modifier_et_ajouter() {
    let (application, _) = application();
    for (rights, is_shown) in [(READER, false), (WRITER, true)] {
        let (_, page) = call(&application, rights, LIST, None).await;
        assert_eq!(page.contains("class=\"geste\""), is_shown);
        assert_eq!(page.contains("/lampes/ajouter"), is_shown);
    }
}

#[tokio::test]
async fn un_projet_sans_ressource_dit_comment_commencer() {
    let (application, _) = application_with(&[]);
    let (status, page) = call(&application, READER, "/administration", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(page.contains("fw generate resource Produit"));
    assert!(!page.contains("Demandez un droit"));
}

#[tokio::test]
async fn sert_les_scripts_de_la_connexion() {
    let (application, _) = application();
    let (_, page) = call(&application, "", "/administration/connexion", None).await;
    for script in ["mot-de-passe.js", "code.js"] {
        let address = format!("/administration/fichiers/{script}");
        assert!(page.contains(&address), "{script}");
        let served = browse(&application, "", &address, None).await;
        assert_eq!(served.status(), StatusCode::OK);
        let kind = served.headers()[header::CONTENT_TYPE].to_str().unwrap();
        assert!(kind.starts_with("text/javascript"), "{kind}");
    }
}

#[tokio::test]
async fn enregistrer_sans_changement_garde_l_element() {
    let (application, lamp) = application();
    let before = lamp.lock().unwrap().clone();
    let (_, page) = call(&application, WRITER, ITEM, None).await;
    let form = format!("_empreinte={}&nom=Phare&etat=use", fingerprint(&page));
    let (status, _) = call(&application, WRITER, ITEM, Some(&form)).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert_eq!(*lamp.lock().unwrap(), before);
}

#[tokio::test]
async fn refuse_d_ecraser_le_travail_d_une_autre_personne() {
    let (application, lamp) = application();
    let (_, page) = call(&application, WRITER, ITEM, None).await;
    lamp.lock().unwrap()["nom"] = json!("Balise");
    let form = format!(
        "_empreinte={}&nom=Lustre&etat=use&etiquettes_ids=1&etiquettes_ids=2",
        fingerprint(&page)
    );
    let (status, page) = call(&application, WRITER, ITEM, Some(&form)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    // Les mêmes liens dans un autre ordre ne sont pas une différence.
    assert_eq!(page.matches("entre-temps").count(), 1);
    // Le menu montre toujours la ressource ouverte, et elle seule.
    assert_eq!(page.matches("aria-current=\"page\"").count(), 1);
    assert!(page.contains("Valeur enregistrée entre-temps : Balise"));
    // La saisie n'est pas perdue, et un second envoi l'enregistre.
    assert!(page.contains("value=\"Lustre\""));
    let form = format!("_empreinte={}&nom=Lustre&etat=use", fingerprint(&page));
    let (status, _) = call(&application, WRITER, ITEM, Some(&form)).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert_eq!(lamp.lock().unwrap()["nom"], "Lustre");
}

#[tokio::test]
async fn montre_la_faute_a_cote_du_champ() {
    let (application, _) = application();
    let (_, page) = call(&application, WRITER, ITEM, None).await;
    let form = format!("_empreinte={}&nom=&etat=use", fingerprint(&page));
    let (status, page) = call(&application, WRITER, ITEM, Some(&form)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(page.contains("aria-invalid=\"true\"") && page.contains("est obligatoire"));
}

#[tokio::test]
async fn la_lecture_seule_ne_propose_ni_n_accepte_d_ecriture() {
    let (application, lamp) = application();
    let (status, page) = call(&application, READER, ITEM, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!page.contains("_empreinte") && !page.contains("/supprimer"));
    for path in [ITEM, "/administration/magasin/lampes/ajouter"] {
        let (status, _) = call(&application, READER, path, Some("nom=a&etat=use")).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{path}");
    }
    assert_eq!(lamp.lock().unwrap()["nom"], "Phare");
    let closed = call(&application, "magasin.lampes.voir", "/administration", None).await;
    assert_eq!(closed.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn une_adresse_hostile_ne_sort_pas_de_la_ressource() {
    let (application, _) = application();
    for id in ["..%2F..%2Fauth", "1%3Fa=b", "99999999999999999999"] {
        let (status, _) = call(&application, WRITER, &format!("{LIST}/{id}"), None).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{id}");
    }
    let (status, _) = call(&application, WRITER, &format!("{LIST}/2"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn un_type_inconnu_laisse_la_lecture_et_l_explique() {
    let (application, _) = application();
    let item = "/administration/magasin/formes/1";
    let (status, page) = call(&application, WRITER, item, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(page.contains("Le champ Forme a un type écrit à la main"));
    let (status, _) = call(&application, WRITER, item, Some("nom=a")).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn un_service_arrete_n_arrete_pas_l_espace() {
    let (application, _) = application();
    let (status, page) = call(&application, READER, "/administration", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(page.contains("Indisponible") && page.contains("1 élément"));
    let list = call(&application, READER, "/administration/magasin/pannes", None).await;
    assert_eq!(list.0, StatusCode::SERVICE_UNAVAILABLE);
    assert!(list.1.contains("<h1>Lampes</h1>"));
}

/// Formulaire d'un fichier, tel qu'un navigateur l'envoie.
async fn upload(application: &Router, content: &str) -> (StatusCode, String) {
    let body = format!(
        "--limite\r\nContent-Disposition: form-data; name=\"fichier\"; filename=\"a.png\"\r\n\r\n{content}\r\n--limite--\r\n"
    );
    let request = Request::builder()
        .method("POST")
        .uri(format!("{ITEM}/fichiers/photo"))
        .header("sec-fetch-site", "same-origin")
        .header(header::COOKIE, format!("{}={WRITER}", SESSION.name()))
        .header(header::CONTENT_TYPE, "multipart/form-data; boundary=limite")
        .body(Body::from(body))
        .unwrap();
    let response = application.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

#[tokio::test]
async fn envoie_refuse_et_retire_un_fichier() {
    let (application, lamp) = application();
    let (status, _) = upload(&application, "image d'un phare").await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert_eq!(lamp.lock().unwrap()["photo"]["size"], 16);

    // Le refus s'explique dans la page de l'élément, et l'ancien fichier reste.
    let (status, page) = upload(&application, "autre chose").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(page.contains("type de fichier refusé") && page.contains("value=\"Phare\""));
    assert_eq!(lamp.lock().unwrap()["photo"]["size"], 16);

    let removal = format!("{ITEM}/fichiers/photo/retirer");
    let (status, _) = call(&application, WRITER, &removal, Some("")).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert!(lamp.lock().unwrap()["photo"].is_null());
    let unknown = format!("{ITEM}/fichiers/nom/retirer");
    let (status, _) = call(&application, WRITER, &unknown, Some("")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn garde_un_lien_que_l_api_ne_propose_plus() {
    let (application, _) = application();
    let (_, page) = call(&application, WRITER, ITEM, None).await;
    assert!(page.contains("Mer"), "{page}");
    let checked = page.matches("name=\"etiquettes_ids\"").count();
    assert_eq!(checked, 2);
}

#[tokio::test]
async fn un_fichier_dans_une_section_reste_un_fichier() {
    let (application, _) = application();
    let (_, page) = call(&application, WRITER, ITEM, None).await;
    assert!(!page.contains("name=\"photo\""));
    assert!(page.contains("type=\"file\""));
}

/// Demande d'un navigateur, avec les entêtes de la réponse.
async fn browse(
    application: &Router,
    rights: &str,
    path: &str,
    form: Option<&str>,
) -> axum::response::Response {
    let method = if form.is_some() { "POST" } else { "GET" };
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header("sec-fetch-site", "same-origin")
        .header(header::ACCEPT, "text/html")
        .header(header::COOKIE, format!("{}={rights}", SESSION.name()))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(form.unwrap_or_default().to_owned()))
        .unwrap();
    application.clone().oneshot(request).await.unwrap()
}

#[tokio::test]
async fn la_connexion_ouvre_l_espace_et_n_en_sort_pas() {
    let (application, _) = application();
    let page = "/administration/connexion";
    let (status, text) = call(&application, "", page, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(text.contains("<h1>Connexion</h1>") && text.contains("Essai"));
    for (next, expected) in [
        ("%2Fadministration%2Fmagasin%2Flampes", LIST),
        ("%2F%2Fpirate.test", "/administration"),
        ("https%3A%2F%2Fpirate.test", "/administration"),
        ("%2Fauth%2Fpages%2Fcompte", "/administration"),
    ] {
        let form = format!("email=a%40b.fr&password=bon&suite={next}");
        let opened = browse(&application, "", page, Some(&form)).await;
        assert_eq!(opened.status(), StatusCode::SEE_OTHER);
        assert_eq!(opened.headers()[header::LOCATION], expected);
        assert!(opened.headers().contains_key(header::SET_COOKIE));
    }
    let form = "email=a%40b.fr&password=secret-faux&suite=";
    let (status, text) = call(&application, "", page, Some(form)).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(text.contains("adresse ou mot de passe incorrect") && text.contains("a@b.fr"));
    assert!(!text.contains("secret-faux"));
}

#[tokio::test]
async fn un_refus_garde_le_style_de_l_espace() {
    let (application, _) = application();
    let unknown = browse(&application, READER, "/administration/rien/du/tout", None).await;
    assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
    let closed = browse(&application, "autre", "/administration", None).await;
    assert_eq!(closed.status(), StatusCode::FORBIDDEN);
    let body = to_bytes(closed.into_body(), usize::MAX).await.unwrap();
    let page = String::from_utf8(body.to_vec()).unwrap();
    assert!(page.contains("<h1>Accès refusé</h1>") && page.contains("Changer de compte"));

    let out = browse(
        &application,
        READER,
        "/administration/deconnexion",
        Some(""),
    )
    .await;
    assert_eq!(
        out.headers()[header::LOCATION],
        "/administration/connexion?avis=deconnecte"
    );
    assert!(out.headers().contains_key(header::SET_COOKIE));
}

/// Une phrase oubliée resterait en français dans une page anglaise.
#[test]
fn chaque_phrase_a_sa_traduction_anglaise() {
    let known = include_str!("../../imbolo-runtime/traductions/en.toml");
    // Le nom entre accolades ne compte pas, seule sa place compte.
    let shape = |text: &str| {
        let mut parts = text.split('{');
        let first = parts.next().unwrap_or_default().to_owned();
        parts.fold(first, |text, part| {
            text + "{}" + part.split_once('}').map_or(part, |(_, rest)| rest)
        })
    };
    let known: Vec<_> = known
        .lines()
        .filter_map(|line| line.strip_prefix('"')?.split_once("\" = "))
        .map(|(phrase, _)| shape(phrase))
        .collect();
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/templates");
    for file in std::fs::read_dir(folder).unwrap() {
        let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
        for start in ["frame.t(\"", "shell.with(\""] {
            for part in text.split(start).skip(1) {
                let phrase = part.split('"').next().unwrap().to_owned();
                assert!(known.contains(&phrase), "« {phrase} » n'est pas traduit");
            }
        }
    }
}

/// Trois lampes, dont l'une est encore employée ailleurs.
fn shelf() -> (Router, Arc<Mutex<Vec<i64>>>) {
    let kept = Arc::new(Mutex::new(vec![1, 2, 3]));
    let lamp = |id: i64| json!({ "id": id, "nom": format!("Lampe {id}"), "etat": "neuf" });
    let list = async move |State(kept): State<Arc<Mutex<Vec<i64>>>>| {
        let lamps: Vec<_> = kept.lock().unwrap().iter().map(|id| lamp(*id)).collect();
        Json(json!(lamps))
    };
    let read = async move |State(kept): State<Arc<Mutex<Vec<i64>>>>, Path(id): Path<i64>| {
        if kept.lock().unwrap().contains(&id) {
            return Ok(Json(lamp(id)));
        }
        Err(Error::new(ErrorKind::NotFound, "lampe introuvable"))
    };
    let delete = async |State(kept): State<Arc<Mutex<Vec<i64>>>>, Path(id): Path<i64>| {
        if id == 2 {
            return Err(Error::new(ErrorKind::Conflict, "encore dans une commande"));
        }
        kept.lock().unwrap().retain(|known| *known != id);
        Ok(StatusCode::NO_CONTENT)
    };
    let api = Routes::new()
        .get("/magasin/lampes", READ, list)
        .get("/magasin/lampes/{id}", READ, read)
        .delete("/magasin/lampes/{id}", WRITE, delete)
        .with_state(Arc::clone(&kept));
    let guard = Guard::new(|token: String| async move {
        Ok(Identity {
            id: 7,
            roles: Vec::new(),
            permissions: token.split('+').map(ToOwned::to_owned).collect(),
        })
    });
    let public = api.into_router(guard.clone());
    let site = Site::new(public.clone(), &[]);
    let space = imbolo_admin::router(site, "essai", RESOURCES, Settings::new(), guard);
    (public.merge(space), kept)
}

#[tokio::test]
async fn supprime_la_selection_et_dit_ce_qui_reste() {
    let (application, kept) = shelf();
    let bulk = format!("{LIST}/suppression-groupee");
    let (_, page) = call(&application, WRITER, LIST, None).await;
    assert_eq!(page.matches("form=\"selection\"").count(), 3);
    let (_, page) = call(&application, READER, LIST, None).await;
    assert!(!page.contains("form=\"selection\""));

    // Sans droit, ni la question ni l'action. Un numéro disparu est laissé de côté.
    let asked = format!("{bulk}?id=1&id=2&id=9");
    let (status, _) = call(&application, READER, &asked, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = call(&application, READER, &bulk, Some("id=1")).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, page) = call(&application, WRITER, &asked, None).await;
    assert!(page.contains("Supprimer ces 2 éléments ?") && page.contains("Lampe 2"));
    assert_eq!(*kept.lock().unwrap(), [1, 2, 3]);
    let (status, _) = call(&application, WRITER, &bulk, None).await;
    assert_eq!(status, StatusCode::SEE_OTHER);

    // Le journal manque ici : les suppressions réussissent quand même.
    let (status, page) = call(&application, WRITER, &bulk, Some("id=1&id=2&id=3")).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(page.contains("encore dans une commande") && page.contains("Éléments supprimés : 2"));
    assert!(!page.contains("Lampe 3"));
    assert_eq!(*kept.lock().unwrap(), [2]);
}

/// Trois lampes dont l'API refuse de changer la deuxième.
fn workshop() -> (Router, Arc<Mutex<Vec<Value>>>) {
    type Lamps = Arc<Mutex<Vec<Value>>>;
    let lamp = |id| json!({ "id": id, "nom": format!("Lampe {id}"), "etat": "neuf", "etiquettes": ["Mer"], "etiquettes_ids": [2], "photo": { "name": "a.png" } });
    let lamps = Arc::new(Mutex::new([1, 2, 3].map(lamp).to_vec()));
    let list = async |State(lamps): State<Lamps>| Json(json!(*lamps.lock().unwrap()));
    let read = async |State(lamps): State<Lamps>, Path(id): Path<i64>| {
        let lamps = lamps.lock().unwrap();
        let found = lamps.iter().find(|lamp| lamp["id"] == id).cloned();
        let missing = || Error::new(ErrorKind::NotFound, "lampe introuvable");
        found.map(Json).ok_or_else(missing)
    };
    let update =
        async |State(lamps): State<Lamps>, Path(id): Path<i64>, Json(body): Json<Value>| {
            if id == 2 {
                return Err(Error::invalid_fields([(
                    "etat",
                    "encore en vitrine".to_owned(),
                )]));
            }
            let mut lamps = lamps.lock().unwrap();
            let lamp = lamps.iter_mut().find(|lamp| lamp["id"] == id).unwrap();
            for (name, value) in body.as_object().unwrap() {
                lamp[name] = value.clone();
            }
            Ok(StatusCode::OK)
        };
    let api = Routes::new()
        .get("/magasin/lampes", READ, list)
        .get("/magasin/lampes/{id}", READ, read)
        .put("/magasin/lampes/{id}", WRITE, update)
        .with_state(Arc::clone(&lamps));
    let guard = Guard::new(|token: String| async move {
        Ok(Identity {
            id: 7,
            roles: Vec::new(),
            permissions: token.split('+').map(ToOwned::to_owned).collect(),
        })
    });
    let public = api.into_router(guard.clone());
    let site = Site::new(public.clone(), &[]);
    let space = imbolo_admin::router(site, "essai", REMOVABLE, Settings::new(), guard);
    (public.merge(space), lamps)
}

/// La suppression demande ici un autre droit que la modification.
const REMOVABLE: &[Resource] = &[Resource {
    access: Rules {
        read: READ,
        create: WRITE,
        update: WRITE,
        delete: Access::Permission("magasin.lampes.supprimer"),
    },
    ..RESOURCES[0]
}];

#[tokio::test]
async fn change_la_selection_et_dit_ce_qui_reste() {
    let (application, lamps) = workshop();
    let bulk = format!("{LIST}/modification-groupee");
    let before = lamps.lock().unwrap().clone();
    let asked = format!("{bulk}?id=1&id=2&id=9");
    let (status, _) = call(&application, READER, &asked, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = call(&application, READER, &bulk, Some("id=1&etat=use")).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, page) = call(&application, WRITER, &asked, None).await;
    assert!(page.contains("Modifier ces 2 éléments") && page.contains("Lampe 2"));
    // Seul un champ à choix convient : ni le nom, ni les liens, ni la photo.
    assert_eq!(page.matches("<select").count(), 1);
    let (status, page) = call(&application, WRITER, &bulk, Some("id=1&etat=")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(page.contains("Choisissez au moins une valeur."));
    let (status, _) = call(&application, WRITER, &bulk, Some("id=1&etat=casse")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(*lamps.lock().unwrap(), before);

    let form = "id=1&id=2&id=3&etat=use&nom=Autre";
    let (status, page) = call(&application, WRITER, &bulk, Some(form)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(page.contains("État : encore en vitrine") && page.contains("Éléments modifiés : 2"));
    assert!(!page.contains("Lampe 3"));
    let mut expected = before;
    expected[0]["etat"] = json!("use");
    expected[2]["etat"] = json!("use");
    assert_eq!(*lamps.lock().unwrap(), expected);
}

#[tokio::test]
async fn chaque_droit_montre_son_action_groupee() {
    let (application, _) = workshop();
    let remover = format!("{READER}+magasin.lampes.supprimer");
    let both = format!("{WRITER}+magasin.lampes.supprimer");
    for (rights, change, remove) in [
        (READER, false, false),
        (WRITER, true, false),
        (&remover, false, true),
        (&both, true, true),
    ] {
        let (_, page) = call(&application, rights, LIST, None).await;
        assert_eq!(page.contains("/modification-groupee"), change, "{rights}");
        assert_eq!(page.contains("/suppression-groupee"), remove, "{rights}");
        let boxes = page.matches("name=\"id\"").count();
        assert_eq!(boxes, if change || remove { 3 } else { 0 }, "{rights}");
    }
}
