//! Lignes ajoutées aux modèles pour chaque lien vers une autre ressource.

use std::collections::BTreeMap;

use super::target::Target;
use super::{Field, Resource, files, sample};

/// Un index PostgreSQL a un nom de 63 caractères au plus, unique dans la base.
const MAXIMUM_INDEX_NAME: usize = 60;

/// Un champ et la ressource qu'il vise.
pub(super) struct Link<'a> {
    pub(super) field: &'a Field,
    pub(super) target: &'a Target,
}

impl Link<'_> {
    /// `categorie_id` désigne `categorie`.
    pub(super) fn name(&self) -> &str {
        self.field.base()
    }

    /// Description de la ressource visée, toujours lue avant le remplissage.
    pub(super) fn resource(&self) -> &Resource {
        self.target.resource.as_deref().expect("lien résolu")
    }

    /// Chemin de la table visée, dans le stockage.
    fn table(&self) -> String {
        format!("super::{}", self.target.snake_name())
    }

    fn row_name(&self) -> String {
        format!("{}_name", self.target.snake_name())
    }

    /// Identifiant enregistré, sous la forme d'une option.
    fn wanted(&self, content: &str) -> String {
        let path = format!("{content}.{}", self.field.name);
        if self.field.optional {
            path
        } else {
            format!("Some({path})")
        }
    }
}

fn links(resource: &Resource) -> Vec<Link<'_>> {
    let fields = resource.fields.iter();
    let links =
        fields.filter_map(|field| field.target.as_ref().map(|target| Link { field, target }));
    links.collect()
}

/// Valeurs de tous les modèles. Sans lien, le code reste celui d'une ressource simple.
pub(super) fn values(resource: &Resource) -> Vec<(&'static str, String)> {
    let links = links(resource);
    let mut values = domain(&links);
    values.extend(service(&links));
    values.push(mock(&links));
    values.extend(storage(resource, &links));
    values.extend(http(&links));
    values.extend(pages(&links));
    values.extend(sample::values(resource, &links));
    values
}

fn each(links: &[Link<'_>], line: impl Fn(&Link<'_>) -> String) -> String {
    links.iter().map(line).collect()
}

/// Rend `text` si la ressource a un lien.
fn when(links: &[Link<'_>], text: &str) -> String {
    if links.is_empty() { "" } else { text }.to_owned()
}

fn domain(links: &[Link<'_>]) -> Vec<(&'static str, String)> {
    let members = each(links, |link| {
        format!("pub {}: Option<String>,\n", link.name())
    });
    vec![
        (
            "{{links_member}}",
            when(
                links,
                "    /// Noms des éléments liés, lus avec l'élément.\n    pub links: {{Name}}Links,\n",
            ),
        ),
        (
            "{{links_struct}}",
            when(
                links,
                &format!(
                    "\n/// Noms des éléments liés. `None` si aucun élément n'est lié.\n#[derive(Debug, Clone, Default, PartialEq, Eq)]\npub struct {{{{Name}}}}Links {{\n{members}}}\n"
                ),
            ),
        ),
        ("{{links_import}}", when(links, ", {{Name}}Links")),
        (
            "{{links_default}}",
            when(links, ", links: Default::default()"),
        ),
        (
            "{{links_empty}}",
            when(links, "links: {{Name}}Links::default(),\n"),
        ),
    ]
}

fn service(links: &[Link<'_>]) -> Vec<(&'static str, String)> {
    let port = each(links, |link| {
        format!(
            "    /// Éléments à proposer pour `{0}`, avec l'élément `current`.\n    async fn {1}_choices(&self, current: Option<i64>) -> fw_runtime::Result<Vec<fw_runtime::input::Choice>>;\n",
            link.field.name,
            link.name()
        )
    });
    let checks = each(links, |link| {
        let (name, field) = (link.name(), &link.field.name);
        let is_absent = if link.field.optional {
            format!("content.{field}.is_some() && links.{name}.is_none()")
        } else {
            format!("links.{name}.is_none()")
        };
        format!(
            "if {is_absent} {{ errors.push((\"{field}\", \"cet élément n'existe pas\".to_owned())); }}\n"
        )
    });
    let methods = each(links, |link| {
        format!(
            "\n    /// Éléments à proposer pour `{0}`, avec l'élément `current`.\n    pub async fn {1}_choices(&self, current: Option<i64>) -> Result<Vec<fw_runtime::input::Choice>> {{\n        self.repository.{1}_choices(current).await\n    }}\n",
            link.field.name,
            link.name()
        )
    });
    vec![
        (
            "{{links_port}}",
            when(
                links,
                &format!(
                    "    /// Noms des éléments liés. Un élément absent n'a pas de nom.\n    async fn links(&self, content: &{{{{Name}}}}Content) -> fw_runtime::Result<{{{{model}}}}::{{{{name}}}}::{{{{Name}}}}Links>;\n{port}"
                ),
            ),
        ),
        (
            "{{links_check}}",
            when(links, "        self.check_links(&content).await?;\n"),
        ),
        (
            "{{links_service}}",
            when(
                links,
                &format!(
                    "\n    /// Refuse un lien vers un élément absent.\n    async fn check_links(&self, content: &{{{{Name}}}}Content) -> Result<()> {{\n        let links = self.repository.links(content).await?;\n        let mut errors = Vec::new();\n{checks}        if errors.is_empty() {{ Ok(()) }} else {{ Err(Error::invalid_fields(errors)) }}\n    }}\n{methods}"
                ),
            ),
        ),
        (
            "{{links_test}}",
            links.first().map(refused_link).unwrap_or_default(),
        ),
    ]
}

/// Stockage simulé des tests du service.
fn mock(links: &[Link<'_>]) -> (&'static str, String) {
    let mock = each(links, |link| {
        format!(
            "\nasync fn {}_choices(&self, _current: Option<i64>) -> Result<Vec<fw_runtime::input::Choice>> {{ Ok(Vec::new()) }}\n",
            link.name()
        )
    });
    let mock_links = each(links, |link| {
        format!(
            "{}: {}.filter(|id| *id > 0).map(|id| id.to_string()),\n",
            link.name(),
            link.wanted("content")
        )
    });
    (
        "{{links_mock}}",
        when(
            links,
            &format!(
                "\n        /// Seul un identifiant positif existe.\n        async fn links(&self, content: &{{{{Name}}}}Content) -> Result<{{{{model}}}}::{{{{name}}}}::{{{{Name}}}}Links> {{\n            Ok({{{{model}}}}::{{{{name}}}}::{{{{Name}}}}Links {{\n{mock_links}            }})\n        }}\n{mock}"
            ),
        ),
    )
}

fn refused_link(link: &Link<'_>) -> String {
    let field = &link.field.name;
    let value = if link.field.optional {
        "Some(-1)"
    } else {
        "-1"
    };
    format!(
        "\n    #[tokio::test]\n    async fn refuse_un_lien_inconnu() {{\n        let service = {{{{Name}}}}Service::new(Arc::new(Mock{{{{Name}}}}Repository::default()));\n        let mut content = content();\n        content.{field} = {value};\n        let error = service.create(content).await.unwrap_err();\n        assert_eq!(error.kind, ErrorKind::Invalid);\n        assert!(error.fields.contains_key(\"{field}\"));\n    }}\n"
    )
}

fn storage(resource: &Resource, links: &[Link<'_>]) -> Vec<(&'static str, String)> {
    let mut values = stored(resource, links);
    // Deux champs peuvent viser la même ressource.
    let targets: BTreeMap<_, _> = links.iter().map(|link| (link.row_name(), link)).collect();
    let names = targets.into_iter().map(|(function, link)| {
        let shown = link.target.shown();
        let shown = shown.map_or_else(|| "row.id.to_string()".to_owned(), |field| format!("row.{}", field.name));
        format!(
            "/// Nom affiché pour un élément de {}.\nfn {function}(row: {}::Model) -> (i64, String) {{\n    (row.id, {shown})\n}}\n\n",
            link.target.name,
            link.table()
        )
    });
    let names = names.collect();
    let keys = each(links, |link| {
        let target = link.resource();
        format!(
            "\n.foreign_key(ForeignKey::create().from(Alias::new(TABLE), Alias::new(\"{}\")).to(Alias::new(\"{}_{}\"), Alias::new(\"id\")))",
            link.field.name, target.module, target.plural
        )
    });
    let indexes = each(links, |link| {
        let name = format!(
            "idx_{}_{}_{}",
            resource.module, resource.plural, link.field.name
        );
        let name = &name[name.len().saturating_sub(MAXIMUM_INDEX_NAME)..];
        format!(
            "?;\n        let mut index = Index::create();\n        index.name(\"{name}\").table(Alias::new(TABLE)).col(Alias::new(\"{}\"));\n        manager.create_index(index).await",
            link.field.name
        )
    });
    values.extend([
        ("{{links_names}}", names),
        ("{{keys}}", keys),
        ("{{indexes}}", indexes),
    ]);
    values
}

/// Lecture des noms d'une page, une fois par lien et non par ligne.
fn completed(resource: &Resource, links: &[Link<'_>]) -> (&'static str, String) {
    let read = each(links, |link| {
        let field = &link.field.name;
        let ids = if link.field.optional {
            format!("filter_map(|row| row.{field})")
        } else {
            format!("map(|row| row.{field})")
        };
        format!(
            "let {}_names = fw_data::links::names::<{1}::Entity>(&self.database, {1}::Column::Id, rows.iter().{ids}.collect(), {2}).await?;\n",
            link.name(),
            link.table(),
            link.row_name()
        )
    });
    let placed = each(links, |link| {
        let (name, field) = (link.name(), &link.field.name);
        if link.field.optional {
            format!("{name}: row.{field}.and_then(|id| {name}_names.get(&id).cloned()),\n")
        } else {
            format!("{name}: {name}_names.get(&row.{field}).cloned(),\n")
        }
    });
    let (link_names, member) = if links.is_empty() {
        (String::new(), "")
    } else {
        let names =
            format!("            let links = {{{{Name}}}}Links {{\n{placed}            }};\n");
        (names, "links, ")
    };
    let read = read + &files::described(resource);
    let placed = link_names + &files::placed(resource);
    let members = format!("{member}{}", files::completed(resource));
    let text = format!(
        "\nimpl Database{{{{Name}}}}Repository {{\n    /// Ajoute ce qui est lu dans d'autres tables, en une requête par champ.\n    async fn complete(&self, rows: Vec<Model>) -> fw_runtime::Result<Vec<{{{{Name}}}}>> {{\n{read}        Ok(rows.into_iter().map(|row| {{\n{placed}            {{{{Name}}}} {{ {members}..row.into() }}\n        }}).collect())\n    }}\n}}\n"
    );
    let is_simple = links.is_empty() && resource.files.is_empty();
    (
        "{{links_complete}}",
        if is_simple { String::new() } else { text },
    )
}

/// Lecture des noms d'un élément et des choix proposés.
fn reading(links: &[Link<'_>]) -> (&'static str, String) {
    let one = each(links, |link| {
        format!(
            "{}: fw_data::links::name::<{1}::Entity>(&self.database, {1}::Column::Id, {2}, {3}).await?,\n",
            link.name(),
            link.table(),
            link.wanted("content"),
            link.row_name()
        )
    });
    let choices = each(links, |link| {
        let table = link.table();
        let order = link
            .target
            .shown()
            .map_or_else(|| "Id".to_owned(), |field| pascal(&field.name));
        format!(
            "\n    async fn {}_choices(&self, current: Option<i64>) -> fw_runtime::Result<Vec<fw_runtime::input::Choice>> {{\n        let columns = [{table}::Column::Id, {table}::Column::{order}];\n        fw_data::links::choices::<{table}::Entity>(&self.database, columns, current, {}).await\n    }}\n",
            link.name(),
            link.row_name()
        )
    });
    (
        "{{links_storage}}",
        when(
            links,
            &format!(
                "\n    async fn links(&self, content: &{{{{Name}}}}Content) -> fw_runtime::Result<{{{{Name}}}}Links> {{\n        Ok({{{{Name}}}}Links {{\n{one}        }})\n    }}\n{choices}"
            ),
        ),
    )
}

/// Lignes différentes quand il faut joindre les noms.
fn stored(resource: &Resource, links: &[Link<'_>]) -> Vec<(&'static str, String)> {
    let pick =
        |simple: &str, linked: &str| if links.is_empty() { simple } else { linked }.to_owned();
    let is_simple = links.is_empty() && resource.files.is_empty();
    let read = |simple: &str, complete: &str| if is_simple { simple } else { complete }.to_owned();
    let member = if links.is_empty() { "" } else { "links, " };
    let updated = format!(
        "{{{{Name}}}} {{ {member}{}..saved.into() }}",
        files::kept(resource)
    );
    vec![
        completed(resource, links),
        reading(links),
        (
            "{{stored_list}}",
            read(
                "        Ok(rows.into_iter().map(Into::into).collect())\n",
                "        self.complete(rows).await\n",
            ),
        ),
        (
            "{{stored_found}}",
            read(
                "        Ok(found.map_err(|e| fw_data::error(&e))?.map(Into::into))\n",
                "        let found = found.map_err(|e| fw_data::error(&e))?;\n        Ok(self.complete(found.into_iter().collect()).await?.pop())\n",
            ),
        ),
        (
            "{{stored_insert}}",
            pick(
                "        let saved = row(content).insert(&self.database).await;\n        saved.map(Into::into).map_err(|e| fw_data::error(&e))\n",
                "        let links = self.links(&content).await?;\n        let saved = row(content).insert(&self.database).await;\n        let saved = saved.map_err(|e| fw_data::error(&e))?;\n        Ok({{Name}} { links, ..saved.into() })\n",
            ),
        ),
        (
            "{{links_before}}",
            when(links, "        let links = self.links(&content).await?;\n"),
        ),
        ("{{stored_update}}", read("saved.into()", &updated)),
    ]
}

/// `code_postal` devient `CodePostal`, comme les colonnes de SeaORM.
pub(super) fn pascal(name: &str) -> String {
    let words = name.split('_').filter(|word| !word.is_empty());
    let words = words.map(|word| {
        let (first, rest) = word.split_at(1);
        first.to_ascii_uppercase() + rest
    });
    words.collect()
}

fn http(links: &[Link<'_>]) -> Vec<(&'static str, String)> {
    vec![
        (
            "{{links_response}}",
            each(links, |link| {
                format!(
                    "/// Nom de l'élément lié, en lecture seule.\n{}: Option<String>,\n",
                    link.name()
                )
            }),
        ),
        ("{{links_name}}", when(links, ", links")),
        (
            "{{from_links}}",
            each(links, |link| format!("{0}: links.{0},\n", link.name())),
        ),
        ("{{choice_import}}", when(links, "Choice, ")),
        (
            "{{current}}",
            when(
                links,
                "/// Élément déjà choisi, toujours proposé.\n#[derive(Deserialize, IntoParams)]\nstruct Current {\n    current: Option<i64>,\n}\n\n",
            ),
        ),
        (
            "{{choice_routes}}",
            each(links, |link| {
                format!(
                    "        .get(\"/choix/{}\", READ, {}_choices)\n        .parameters::<Current>()\n        .returns_list::<Choice>(StatusCode::OK)\n",
                    link.field.name,
                    link.name()
                )
            }),
        ),
        (
            "{{choice_handlers}}",
            each(links, |link| {
                format!(
                    "\nasync fn {0}_choices(\n    State(service): Service,\n    Query(Current {{ current }}): Query<Current>,\n) -> Result<Json<Vec<Choice>>> {{\n    Ok(Json(service.{0}_choices(current).await?))\n}}\n",
                    link.name()
                )
            }),
        ),
    ]
}

const CREATE_PAGE: &str = "async fn create_page(frame: Frame) -> Page<FormPage> {\n    Page(FormPage::new(frame, FormState::default(), None))\n}\n\n";
const CREATE_PAGE_WITH_CHOICES: &str = "async fn create_page(State(service): Service, frame: Frame) -> Result<Page<FormPage>> {\n    let form = FormState::default();\n    let choices = Choices::read(&service, &form).await?;\n    Ok(Page(FormPage::new(frame, form, choices, None)))\n}\n\n";

fn pages(links: &[Link<'_>]) -> Vec<(&'static str, String)> {
    let members = each(links, |link| format!("{}: Vec<Choice>,\n", link.field.name));
    let read = each(links, |link| {
        format!(
            "{0}: service.{1}_choices(current(\"{0}\")).await?,\n",
            link.field.name,
            link.name()
        )
    });
    let create = if links.is_empty() {
        CREATE_PAGE
    } else {
        CREATE_PAGE_WITH_CHOICES
    };
    vec![
        ("{{choices_member}}", when(links, "    choices: Choices,\n")),
        (
            "{{choices_struct}}",
            when(
                links,
                &format!(
                    "\n/// Éléments proposés pour chaque lien.\nstruct Choices {{\n{members}}}\n\nimpl Choices {{\n    /// L'élément déjà choisi est toujours proposé : enregistrer ne change pas un lien sans le dire.\n    async fn read(service: &{{{{Name}}}}Service, form: &FormState) -> Result<Self> {{\n        let current = |name: &str| form.value(name).parse().ok();\n        Ok(Self {{\n{read}        }})\n    }}\n}}\n"
                ),
            ),
        ),
        ("{{choices_parameter}}", when(links, ", choices: Choices")),
        ("{{choices_field}}", when(links, "choices, ")),
        ("{{create_page}}", create.to_owned()),
        (
            "{{choices_state}}",
            when(
                links,
                "let choices = Choices::read(&service, &state).await?;\n",
            ),
        ),
        (
            "{{choices_form}}",
            when(
                links,
                "    let choices = Choices::read(&service, &form).await?;\n",
            ),
        ),
        ("{{choices}}", when(links, ", choices")),
    ]
}
