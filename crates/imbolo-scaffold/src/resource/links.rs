//! Lignes ajoutées aux modèles pour chaque lien vers une autre ressource.

mod storage;

use super::target::Target;
use super::{Field, Resource, sample};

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

    /// Constante qui décrit la ressource visée, dans le stockage.
    fn constant(&self) -> String {
        format!("{}_LINK", self.target.snake_name().to_ascii_uppercase())
    }

    /// Vrai pour plusieurs éléments.
    pub(super) fn is_many(&self) -> bool {
        self.field.is_many()
    }

    /// Type du nom affiché, dans le métier et dans la réponse.
    fn shown_type(&self) -> &'static str {
        if self.is_many() {
            "Vec<String>"
        } else {
            "Option<String>"
        }
    }

    /// Type des éléments déjà choisis, à toujours proposer.
    fn current_type(&self) -> &'static str {
        if self.is_many() {
            "Vec<i64>"
        } else {
            "Option<i64>"
        }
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
    values.extend(storage::values(resource, &links));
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
        format!("pub {}: {},\n", link.name(), link.shown_type())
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
                    "\n/// Noms des éléments liés. Rien si aucun élément n'est lié.\n#[derive(Debug, Clone, Default, PartialEq, Eq)]\npub struct {{{{Name}}}}Links {{\n{members}}}\n"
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
            "    /// Éléments à proposer pour `{0}`, avec l'élément `current`.\n    async fn {1}_choices(&self, current: {2}) -> imbolo_runtime::Result<Vec<imbolo_runtime::input::Choice>>;\n",
            link.field.name,
            link.name(),
            link.current_type()
        )
    });
    let checks = each(links, |link| {
        let (name, field) = (link.name(), &link.field.name);
        let is_absent = if link.is_many() {
            // Un identifiant répété compte une fois.
            format!(
                "links.{name}.len() < content.{field}.iter().collect::<std::collections::BTreeSet<_>>().len()"
            )
        } else if link.field.optional {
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
            "\n    /// Éléments à proposer pour `{0}`, avec l'élément `current`.\n    pub async fn {1}_choices(&self, current: {2}) -> Result<Vec<imbolo_runtime::input::Choice>> {{\n        self.repository.{1}_choices(current).await\n    }}\n",
            link.field.name,
            link.name(),
            link.current_type()
        )
    });
    vec![
        (
            "{{links_port}}",
            when(
                links,
                &format!(
                    "    /// Noms des éléments liés. Un élément absent n'a pas de nom.\n    async fn links(&self, content: &{{{{Name}}}}Content) -> imbolo_runtime::Result<{{{{model}}}}::{{{{name}}}}::{{{{Name}}}}Links>;\n{port}"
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
            "\nasync fn {}_choices(&self, _current: {}) -> Result<Vec<imbolo_runtime::input::Choice>> {{ Ok(Vec::new()) }}\n",
            link.name(),
            link.current_type()
        )
    });
    let mock_links = each(links, |link| {
        if link.is_many() {
            return format!(
                "{}: content.{}.iter().filter(|id| **id > 0).map(ToString::to_string).collect(),\n",
                link.name(),
                link.field.name
            );
        }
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
    let value = if link.is_many() {
        "vec![-1]"
    } else if link.field.optional {
        "Some(-1)"
    } else {
        "-1"
    };
    format!(
        "\n    #[tokio::test]\n    async fn refuse_un_lien_inconnu() {{\n        let service = {{{{Name}}}}Service::new(Arc::new(Mock{{{{Name}}}}Repository::default()));\n        let mut content = content();\n        content.{field} = {value};\n        let error = service.create(content).await.unwrap_err();\n        assert_eq!(error.kind, ErrorKind::Invalid);\n        assert!(error.fields.contains_key(\"{field}\"));\n    }}\n"
    )
}

/// Constante qui désigne la table de liaison d'un champ, dans le stockage.
pub(super) fn join_constant(field: &Field) -> String {
    format!("{}_JOIN", field.base().to_ascii_uppercase())
}

/// Table de liaison d'un champ.
pub(super) fn join_table(resource: &Resource, field: &Field) -> String {
    format!("{}_{}_{}", resource.module, resource.plural, field.base())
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
                let comment = if link.is_many() {
                    "Noms des éléments liés, dans l'ordre des identifiants"
                } else {
                    "Nom de l'élément lié"
                };
                format!(
                    "/// {comment}, en lecture seule.\n{}: {},\n",
                    link.name(),
                    link.shown_type()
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
                    "        .get(\"/choix/{}\", READ, {}_choices)\n        .summary(\"Éléments à proposer pour `{}`\")\n        .parameters::<Current>()\n        .returns_list::<Choice>(StatusCode::OK)\n",
                    link.field.name,
                    link.name(),
                    link.field.name
                )
            }),
        ),
        (
            "{{choice_handlers}}",
            each(links, |link| {
                let current = if link.is_many() {
                    "current.into_iter().collect()"
                } else {
                    "current"
                };
                format!(
                    "\nasync fn {0}_choices(\n    State(service): Service,\n    Query(Current {{ current }}): Query<Current>,\n) -> Result<Json<Vec<Choice>>> {{\n    Ok(Json(service.{0}_choices({current}).await?))\n}}\n",
                    link.name()
                )
            }),
        ),
    ]
}

const CREATE_PAGE: &str = "async fn create_page(frame: Frame) -> Page<FormPage> {\n    Page(FormPage::new(frame, {{form_start}}, None))\n}\n\n";
const CREATE_PAGE_WITH_CHOICES: &str = "async fn create_page(State(service): Service, frame: Frame) -> Result<Page<FormPage>> {\n    let form = {{form_start}};\n    let choices = Choices::read(&service, &form).await?;\n    Ok(Page(FormPage::new(frame, form, choices, None)))\n}\n\n";

fn pages(links: &[Link<'_>]) -> Vec<(&'static str, String)> {
    let members = each(links, |link| format!("{}: Vec<Choice>,\n", link.field.name));
    let read = each(links, |link| {
        let first = if link.is_many() {
            ""
        } else {
            ".into_iter().next()"
        };
        format!(
            "{0}: service.{1}_choices(form.ids(\"{0}\"){first}).await?,\n",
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
                    "\n/// Éléments proposés pour chaque lien.\nstruct Choices {{\n{members}}}\n\nimpl Choices {{\n    /// L'élément déjà choisi est toujours proposé : enregistrer ne change pas un lien sans le dire.\n    async fn read(service: &{{{{Name}}}}Service, form: &FormState) -> Result<Self> {{\n        Ok(Self {{\n{read}        }})\n    }}\n}}\n"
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
