//! Lignes ajoutées aux modèles pour chaque fichier joint.
//!
//! Un fichier a ses propres URL : il n'entre ni dans le contenu, ni dans la recherche.

use std::str::FromStr;

use super::{Field, Resource, is_identifier, labels, pages};

/// Fichier joint à chaque élément, écrit `photo:file?`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    /// Nom, en minuscules.
    pub name: String,
    /// Libellé choisi. Sans lui, le nom sert de libellé.
    pub label: Option<String>,
}

impl Attachment {
    pub(crate) fn label(&self) -> String {
        let default = || pages::label(&self.name);
        self.label.clone().unwrap_or_else(default)
    }
}

/// Partie d'une ressource, telle que la commande la reçoit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    /// Valeur enregistrée avec l'élément.
    Field(Field),
    /// Fichier envoyé à part.
    File(Attachment),
}

impl FromStr for Part {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let Some((name, kind @ ("file" | "file?"))) = text.split_once(':') else {
            return text.parse().map(Self::Field);
        };
        if !is_identifier(name) || name == "id" {
            return Err(format!("nom de champ « {name} » invalide ou réservé"));
        }
        if kind == "file" {
            return Err(format!(
                "écrire {name}:file?, car le fichier s'ajoute après la création de l'élément"
            ));
        }
        let name = name.to_owned();
        Ok(Self::File(Attachment { name, label: None }))
    }
}

/// PostgreSQL et MySQL limitent un nom de table à 63 ou 64 caractères.
pub(super) const MAXIMUM_TABLE_NAME: usize = 60;

pub(super) fn table(resource: &Resource, file: &Attachment) -> String {
    format!("{}_{}_{}", resource.module, resource.plural, file.name)
}

fn table_constant(file: &Attachment) -> String {
    format!("{}_TABLE", file.name.to_ascii_uppercase())
}

fn each(resource: &Resource, line: impl Fn(&Attachment) -> String) -> String {
    resource.files.iter().map(line).collect()
}

/// Remplit une ligne avec le nom du champ.
fn named(resource: &Resource, line: &str) -> String {
    each(resource, |file| line.replace("{file}", &file.name))
}

/// Valeurs de tous les modèles. Sans fichier, elles sont vides.
pub(super) fn values(resource: &Resource) -> Vec<(&'static str, String)> {
    let named = |line| named(resource, line);
    let mut values = vec![
        (
            "{{files_member}}",
            named(
                "    /// Fichier joint, envoyé à part.\n    pub {file}: Option<imbolo_runtime::file::FileInfo>,\n",
            ),
        ),
        ("{{files_default}}", named(", {file}: None")),
        ("{{files_empty}}", named("{file}: None,\n")),
        (
            "{{files_port}}",
            named(
                "    /// Fichiers `{file}` de chaque élément.\n    fn {file}(&self) -> &dyn imbolo_runtime::file::FileStore;\n",
            ),
        ),
        (
            "{{files_service}}",
            named(
                "\n    /// Fichiers `{file}` de chaque élément. Ajouter ici les règles du projet.\n    pub fn {file}(&self) -> &dyn imbolo_runtime::file::FileStore {\n        self.repository.{file}()\n    }\n",
            ),
        ),
        (
            "{{files_mock}}",
            named(
                "\n        fn {file}(&self) -> &dyn imbolo_runtime::file::FileStore {\n            unimplemented!(\"aucun fichier dans ces tests\")\n        }\n",
            ),
        ),
        ("{{files_name}}", named(", {file}")),
        ("{{from_files}}", named("{file},\n")),
        (
            "{{files_response}}",
            each(resource, |file| {
                let label = labels::field_comment(file.label.as_ref(), None);
                format!(
                    "/// Fichier joint, en lecture seule. L'envoyer à `/fichiers/{0}`.\n{label}{0}: Option<imbolo_runtime::file::FileInfo>,\n",
                    file.name
                )
            }),
        ),
        (
            "{{file_routes}}",
            named(
                "        .file(\"/{id}/fichiers/{file}\", READ, WRITE, |service: &Arc<{{Name}}Service>| service.{file}())\n",
            ),
        ),
        (
            "{{files_expected}}",
            named("    expected[\"{file}\"] = json!(null);\n"),
        ),
        ("{{files_test}}", test(resource)),
    ];
    values.extend(storage(resource));
    values.extend(pages(resource));
    values
}

fn storage(resource: &Resource) -> Vec<(&'static str, String)> {
    let constants = each(resource, |file| {
        format!(
            "const {}: &str = \"{}\";\n",
            table_constant(file),
            table(resource, file)
        )
    });
    let opened = each(resource, |file| {
        format!(
            "{}: Files::new(database.clone(), {}),\n",
            file.name,
            table_constant(file)
        )
    });
    let up = each(resource, |file| {
        format!(
            "?;\n        files::create_table(manager, {}, TABLE).await",
            table_constant(file)
        )
    });
    let down = each(resource, |file| {
        format!(
            "        files::drop_table(manager, {}).await?;\n",
            table_constant(file)
        )
    });
    let import = if resource.files.is_empty() {
        ""
    } else {
        "use imbolo_data::files::{self, Files};\nuse imbolo_runtime::file::FileStore;\n"
    };
    vec![
        ("{{files_import}}", import.to_owned()),
        ("{{files_tables}}", constants),
        ("{{files_opened}}", opened),
        ("{{files_fields}}", named(resource, "    {file}: Files,\n")),
        (
            "{{files_storage}}",
            named(
                resource,
                "\n    fn {file}(&self) -> &dyn FileStore {\n        &self.{file}\n    }\n",
            ),
        ),
        ("{{files_up}}", up),
        ("{{files_down}}", down),
    ]
}

/// Lecture des fichiers d'une page de la liste, en une requête par champ.
pub(super) fn described(resource: &Resource) -> String {
    named(
        resource,
        "let mut {file} = self.{file}.describe(rows.iter().map(|row| row.id).collect()).await?;\n",
    )
}

pub(super) fn placed(resource: &Resource) -> String {
    named(resource, "let {file} = {file}.remove(&row.id);\n")
}

/// Champs d'un élément complété, par exemple `links, photo, `.
pub(super) fn completed(resource: &Resource) -> String {
    named(resource, "{file}, ")
}

/// Une modification garde les fichiers : la réponse les relit.
pub(super) fn kept(resource: &Resource) -> String {
    named(
        resource,
        "{file}: self.{file}.describe(vec![id]).await?.remove(&id), ",
    )
}

/// Page de chaque fichier, avec l'attribut qui désigne son gabarit.
pub(super) fn page(resource: &Resource, template: &str) -> (&'static str, String) {
    let page = if resource.files.is_empty() {
        String::new()
    } else {
        FILE_PAGE.replace("{template}", template)
    };
    ("{{file_page}}", page)
}

/// Adresses et test des pages.
fn pages(resource: &Resource) -> Vec<(&'static str, String)> {
    let routes = named(
        resource,
        "        .page(\"/{id}/{file}\", READ, {file}_page)\n        .file_form(\"/{id}/{file}\", WRITE, |service: &Arc<{{Name}}Service>| service.{file}())\n",
    );
    let handlers = each(resource, |file| {
        format!(
            "\nasync fn {0}_page(\n    State(service): Service,\n    frame: Frame,\n    Path(id): Path<i64>,\n) -> Result<Page<FilePage>> {{\n    let file = service.find(id).await?.{0};\n    Ok(Page(FilePage::new(frame, id, \"{0}\", \"{1}\", file)))\n}}\n",
            file.name,
            file.label()
        )
    });
    let first = resource.files.first();
    let test = first.map(|file| PAGE_TEST.replace("<champ>", &file.name));
    vec![
        ("{{file_page_routes}}", routes),
        ("{{file_page_handlers}}", handlers),
        ("{{file_page_test}}", test.unwrap_or_default()),
    ]
}

const FILE_PAGE: &str = r#"
{template}
struct FilePage {
    frame: Frame,
    title: String,
    /// Nom du fichier, vide s'il n'y en a pas.
    name: String,
    is_image: bool,
    /// Adresse du contenu.
    content: String,
    action: String,
    can_write: bool,
}

impl FilePage {
    fn new(frame: Frame, id: i64, field: &str, label: &str, file: Option<imbolo_runtime::file::FileInfo>) -> Self {
        Self {
            title: format!("{} : {}", frame.t("{{label}}"), frame.t(label)),
            is_image: file.as_ref().is_some_and(imbolo_runtime::file::FileInfo::is_image),
            name: file.map(|file| file.name).unwrap_or_default(),
            content: format!("/api/v1/{{module}}/{{plural}}/{id}/fichiers/{field}"),
            action: format!("{LIST}/{id}/{field}"),
            can_write: frame.allows(WRITE),
            frame,
        }
    }
}
"#;

/// Le premier fichier suffit : les autres ont le même code.
fn test(resource: &Resource) -> String {
    let Some(file) = resource.files.first() else {
        return String::new();
    };
    let access = if resource.is_public { "" } else { ACCESS_TEST };
    TEST.replace("{access}", access)
        .replace("<champ>", &file.name)
}

const ACCESS_TEST: &str = r#"
    let (email, password) = (App::unique_email(), "une phrase assez longue");
    app.register(&email, password).await;
    assert_eq!(app.login(&email, password).await, 200);
    assert_eq!(app.get(&file).await.0, 200);
    assert_eq!(app.upload("PUT", &file, BINARY, PNG.to_vec()).await.0, 403);
    assert_eq!(app.delete(&file).await.0, 403);
    app.login_as_administrator().await;
"#;

const TEST: &str = r#"
const BINARY: &str = "application/octet-stream";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nimage";

#[tokio::test]
async fn joint_un_fichier() {
{{start}}    let body = {{call_body}};
    let (_, created) = app.post(PATH, body.clone()).await;
    let url = format!("{PATH}/{}", created["id"]);
    let file = format!("{url}/fichiers/<champ>");
    assert_eq!(app.get(&file).await.0, 404);
    // Plus grand que la limite des autres demandes.
    let large = vec![7; 3 * 1024 * 1024];
    let (status, sent) = app.upload("PUT", &file, BINARY, large).await;
    assert_eq!((status, &sent["size"]), (200, &json!(3 * 1024 * 1024)));
    assert_eq!(app.header(&file, "content-type").await, BINARY);

    let named = format!("{file}?name=essai.png");
    let (_, sent) = app.upload("PUT", &named, BINARY, PNG.to_vec()).await;
    assert_eq!(sent, json!({ "name": "essai.png", "media_type": "image/png", "size": PNG.len() }));
    assert_eq!(app.header(&file, "content-type").await, "image/png");
{access}
    // Modifier l'élément garde le fichier, le supprimer l'emporte.
    let (status, updated) = app.put(&url, body).await;
    assert_eq!((status, &updated["<champ>"]), (200, &sent));
    assert_eq!(app.get(&url).await.1["<champ>"], sent);
    let (_, list) = app.get(&format!("{PATH}?sort=-id")).await;
    let listed = list.as_array().unwrap().iter().find(|item| item["id"] == created["id"]);
    assert_eq!(listed.unwrap()["<champ>"], sent);
    assert_eq!(app.delete(&url).await.0, 204);
    assert_eq!(app.get(&file).await.0, 404);
}
"#;

const PAGE_TEST: &str = r#"
#[tokio::test]
async fn joint_un_fichier_depuis_une_page() {
{{start}}    let (_, element) = app.post(API, {{call_body}}).await;
    let page = format!("{PAGES}/{}/<champ>", element["id"]);
    assert_eq!(app.page(&page).await.status, 200);
    let form = "--limite\r\nContent-Disposition: form-data; name=\"fichier\"; filename=\"essai.html\"\r\n\r\n<script>\r\n--limite--\r\n";
    let media_type = "multipart/form-data; boundary=limite";
    assert_eq!(app.upload("POST", &page, media_type, form.into()).await.0, 303);
    let sent = app.page(&page).await;
    assert!(sent.body.contains("essai.html"), "{}", sent.body);
    assert!(!sent.body.contains("<img"), "une page envoyée ne s'affiche pas");
    let removal = format!("{page}/suppression");
    assert_eq!(app.upload("POST", &removal, media_type, Vec::new()).await.0, 303);
    assert!(!app.page(&page).await.body.contains("essai.html"));
}
"#;
