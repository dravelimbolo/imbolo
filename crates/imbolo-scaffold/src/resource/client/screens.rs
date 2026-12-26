//! Éléments d'une liste et fiche d'un élément, dans les trois clients.

use super::super::layout::{self, Shape, shape};
use super::super::search::is_sortable;
use super::super::{Field, Resource};
use super::syntax::Syntax;
use super::{display, displayed, headers, when};

const IMAGES: [&str; 3] = [
    "<Vignette adresse={pictureOf(item)} />",
    "<Vignette :adresse=\"pictureOf(item)\" />",
    "@if (pictureOf(item); as address) {
<img class=\"objet-image\" [src]=\"address\" alt=\"\" loading=\"lazy\" />
} @else {
<span class=\"objet-image sans-image\"><svg appIcone nom=\"image\"></svg></span>
}",
];
/// Un nom connu donne son dessin, sinon la ressource prête le sien.
const DRAWINGS: [&str; 3] = [
    "<span className=\"dessin\"><Icone nom={iconNamed(nameOf(item)) ?? screen.icon} /></span>",
    "<span class=\"dessin\"><Icone :nom=\"iconNamed(nameOf(item)) ?? screen.icon\" /></span>",
    "<span class=\"dessin\"><svg appIcone [nom]=\"iconNamed(nameOf(item)) ?? icon\"></svg></span>",
];

const REACT_CONTENT: &str = "/** Fiche de l'élément, sous son nom. */
export function Contenu({ item }: { item: Item }) {
  return (
    <>
{{react_sheet}}    </>
  );
}

";

pub(super) fn values(resource: &Resource) -> Vec<(&'static str, String)> {
    let mut values = Vec::from(named(resource));
    values.extend(list(resource));
    values.extend(sheet(resource));
    let has_picture = !resource.files.is_empty();
    for (syntax, names, index) in [
        (Syntax::React, REACT, 0),
        (Syntax::Vue, VUE, 1),
        (Syntax::Angular, ANGULAR, 2),
    ] {
        let [cell, fact, card, sheet, picture] = names;
        let drawing = if has_picture { IMAGES } else { DRAWINGS };
        values.extend([
            (cell, cells(resource, syntax)),
            (fact, tile_fact(resource, syntax)),
            (card, summary(resource, syntax)),
            (sheet, content(resource, syntax)),
            (picture, drawing[index].to_owned()),
        ]);
    }
    values
}

/// Nom et dessin d'un élément.
fn named(resource: &Resource) -> [(&'static str, String); 3] {
    let (name, import) = layout::title_field(resource).map_or_else(
        || {
            (
                "`${t(\"{{label}}\")} ${item.id}`".to_owned(),
                LANGUAGE.to_owned(),
            )
        },
        |field| (format!("shown(item.{})", field.name), import(&["shown"])),
    );
    [
        ("{{item_name}}", name),
        ("{{name_import}}", import),
        ("{{resource_icon}}", icon(resource).to_owned()),
    ]
}

/// Éléments de la liste, sous la forme qui leur convient.
fn list(resource: &Resource) -> Vec<(&'static str, String)> {
    let columns = layout::columns(resource);
    let titles = |line: fn(&Field) -> String| columns.iter().copied().map(line).collect();
    let is_sorted = columns.iter().any(|field| is_sortable(field));
    let is_translated = is_translated(resource);
    let displays = item_displays(resource);
    let [react, vue, angular] = if shape(resource) == Shape::Table {
        TABLE_INPUTS
    } else {
        ITEMS_INPUTS
    };
    vec![
        ("{{items_display_import}}", import(&displays)),
        ("{{items_language_import}}", when(is_translated, LANGUAGE)),
        ("{{angular_items_displays}}", members(&displays)),
        (
            "{{angular_items_language}}",
            when(is_translated, "  protected readonly t = t;\n"),
        ),
        ("{{react_headers}}", titles(headers::react)),
        ("{{vue_headers}}", titles(headers::vue)),
        ("{{angular_headers}}", titles(headers::angular)),
        (
            "{{react_items_criteria_import}}",
            format!(
                "import {{ type Criteria{} }} from \"../../../api/criteria\";\n",
                when(is_sorted, ", withParameters")
            ),
        ),
        ("{{react_elements}}", react.to_owned()),
        ("{{vue_elements}}", vue.to_owned()),
        ("{{angular_elements}}", angular.to_owned()),
    ]
}

/// Fiche de l'élément.
fn sheet(resource: &Resource) -> Vec<(&'static str, String)> {
    let has_picture = !resource.files.is_empty();
    let is_private = !resource.is_public;
    let displays = sheet_displays(resource);
    let (class, members_of) = if has_picture {
        ("fiche fiche-illustree", ANGULAR_PICTURE)
    } else {
        ("fiche fiche-dessinee", ANGULAR_DRAWING)
    };
    // Un nom seul n'a rien d'autre à montrer.
    let has_content = !content(resource, Syntax::React).is_empty();
    vec![
        ("{{sheet_display_import}}", import(&displays)),
        ("{{angular_sheet_displays}}", members(&displays)),
        ("{{sheet_class}}", class.to_owned()),
        ("{{sheet_component}}", when(has_picture, ", Vignette")),
        ("{{sheet_imports}}", sheet_imports(resource)),
        ("{{angular_sheet_members}}", members_of.to_owned()),
        (
            "{{vue_computed_import}}",
            when(is_private, "import { computed } from \"vue\";\n"),
        ),
        ("{{angular_computed}}", when(is_private, "computed, ")),
        ("{{react_content}}", when(has_content, REACT_CONTENT)),
        (
            "{{react_content_import}}",
            when(has_content, "import { Contenu } from \"./Champs\";\n"),
        ),
        (
            "{{react_content_element}}",
            when(has_content, "            <Contenu item={item} />\n"),
        ),
    ]
}

const LANGUAGE: &str = "import { t } from \"../../../api/language\";\n";
const ANGULAR_PICTURE: &str = "  protected readonly pictureOf = pictureOf;\n";
const ANGULAR_DRAWING: &str = "  protected readonly iconNamed = iconNamed;
  protected readonly icon = screen.icon;
";
/// Valeurs données à la liste d'éléments, dans React, Vue puis Angular.
const ITEMS_INPUTS: [&str; 3] = ["items={items}", ":items=\"items\"", "[items]=\"items()\""];
const TABLE_INPUTS: [&str; 3] = [
    "items={items} criteria={criteria} pages={pages} rights={rights}",
    ":items=\"items\" :criteria=\"criteria\" :pages=\"pages\" :rights=\"rights\"",
    "[items]=\"items()\" [criteria]=\"criteria()\" [pages]=\"pages()\" [rights]=\"rights()\"",
];
const REACT: [&str; 5] = [
    "{{react_cells}}",
    "{{react_tile_fact}}",
    "{{react_card_facts}}",
    "{{react_sheet}}",
    "{{react_drawing}}",
];
const VUE: [&str; 5] = [
    "{{vue_cells}}",
    "{{vue_tile_fact}}",
    "{{vue_card_facts}}",
    "{{vue_sheet}}",
    "{{vue_drawing}}",
];
const ANGULAR: [&str; 5] = [
    "{{angular_cells}}",
    "{{angular_tile_fact}}",
    "{{angular_card_facts}}",
    "{{angular_sheet}}",
    "{{angular_drawing}}",
];

/// Lecture de l'image d'un élément, ou choix de son dessin.
fn sheet_imports(resource: &Resource) -> String {
    if resource.files.is_empty() {
        "import { iconNamed } from \"../../../api/icons\";\nimport screen from \"./routes\";\n"
    } else {
        "import { pictureOf } from \"./fichiers\";\n"
    }
    .to_owned()
}

/// Dessin qui convient au titre, écrit dans la route : le projet peut le changer.
fn icon(resource: &Resource) -> &'static str {
    imbolo_icons::icon_or_default(&resource.title())
}

fn import(functions: &[&str]) -> String {
    if functions.is_empty() {
        return String::new();
    }
    let names = functions.join(", ");
    format!("import {{ {names} }} from \"../../../api/display\";\n")
}

fn members(functions: &[&str]) -> String {
    let member = |name: &&str| format!("  protected readonly {name} = {name};\n");
    functions.iter().map(member).collect()
}

/// Fonctions d'affichage de ces champs, dans l'ordre alphabétique.
fn displays<'a>(fields: impl IntoIterator<Item = &'a Field>) -> Vec<&'static str> {
    let mut functions: Vec<_> = fields.into_iter().map(display).collect();
    functions.sort_unstable();
    functions.dedup();
    functions
}

/// Valeurs courtes montrées avec une image.
fn short(resource: &Resource) -> impl Iterator<Item = &Field> {
    layout::amount(resource)
        .into_iter()
        .chain(layout::facts(resource))
}

fn item_displays(resource: &Resource) -> Vec<&'static str> {
    match shape(resource) {
        Shape::Pictures => displays(short(resource)),
        Shape::Tiles => displays(layout::tile_field(resource)),
        Shape::Table => displays(layout::columns(resource)),
    }
}

fn sheet_displays(resource: &Resource) -> Vec<&'static str> {
    let head = short(resource).filter(|_| !resource.files.is_empty());
    let fields = head.chain(layout::long_texts(resource));
    displays(fields.chain(layout::details(resource)))
}

/// Vrai si la liste écrit un libellé.
fn is_translated(resource: &Resource) -> bool {
    match shape(resource) {
        Shape::Pictures => {
            layout::amount(resource).is_some()
                || layout::facts(resource).any(|field| !layout::stands_alone(field))
        }
        Shape::Tiles => layout::tile_field(resource).is_some_and(|f| !layout::stands_alone(f)),
        Shape::Table => true,
    }
}

/// La première colonne nomme l'élément et ouvre sa fiche.
fn cells(resource: &Resource, syntax: Syntax) -> String {
    let class = syntax.class();
    let columns = layout::columns(resource).into_iter().enumerate();
    let cells = columns.map(|(index, field)| {
        let value = syntax.value(&displayed(field));
        if index == 0 {
            let icon = syntax.resource_icon();
            let content = format!("<span {class}=\"dessin\">{icon}</span>{value}");
            let link = syntax.link("fiche", &content);
            return format!("          <th scope=\"row\">{link}</th>\n");
        }
        let icon = layout::value_icon(field);
        let icon = icon.map_or_else(String::new, |icon| syntax.icon(icon));
        let label = if layout::needs_label(field) {
            syntax.column(&field.label())
        } else {
            String::new()
        };
        format!("          <td{label}>{icon}{value}</td>\n")
    });
    cells.collect()
}

fn fact(field: &Field, syntax: Syntax) -> String {
    let value = syntax.value(&displayed(field));
    if layout::stands_alone(field) {
        format!("<span>{value}</span>")
    } else {
        format!("<span>{} {value}</span>", syntax.label(&field.label()))
    }
}

fn facts(facts: &[String], syntax: Syntax) -> String {
    if facts.is_empty() {
        return String::new();
    }
    let class = syntax.class();
    format!("<span {class}=\"objet-faits\">{}</span>\n", facts.join(" "))
}

fn tile_fact(resource: &Resource, syntax: Syntax) -> String {
    let field = layout::tile_field(resource).map(|field| fact(field, syntax));
    facts(field.as_slice(), syntax)
}

/// Montant et valeurs courtes.
fn summary(resource: &Resource, syntax: Syntax) -> String {
    let class = syntax.class();
    let amount = layout::amount(resource).map(|field| {
        let (label, value) = (field.label(), syntax.value(&displayed(field)));
        let label = syntax.label(&label);
        format!(
            "<span {class}=\"objet-montant\"><span {class}=\"lu\">{label}</span> {value}</span>\n"
        )
    });
    let short: Vec<_> = layout::facts(resource).map(|f| fact(f, syntax)).collect();
    amount.unwrap_or_default() + &facts(&short, syntax)
}

/// Contenu de la fiche, sous le nom de l'élément.
fn content(resource: &Resource, syntax: Syntax) -> String {
    let class = syntax.class();
    let mut text = String::new();
    let summary = summary(resource, syntax);
    if !resource.files.is_empty() && !summary.is_empty() {
        text += &format!("<div {class}=\"fiche-tarif\">\n{summary}</div>\n");
    }
    for field in layout::long_texts(resource) {
        text += &syntax.story(field, &displayed(field));
        text += "\n";
    }
    let line = |label: &str, value: &str| {
        format!(
            "<div><dt>{}</dt><dd>{value}</dd></div>\n",
            syntax.label(label)
        )
    };
    let fields = layout::details(resource);
    let fields = fields.map(|field| line(&field.label(), &syntax.value(&displayed(field))));
    let files = resource.files.iter().map(|file| {
        let name = format!("item.{}?.name ?? t(\"Aucun fichier\")", file.name);
        let link = syntax.link(&file.name, &syntax.value(&name));
        line(&file.label(), &link)
    });
    let lines: String = fields.chain(files).collect();
    if !lines.is_empty() {
        text += &format!("<dl {class}=\"valeurs\">\n{lines}</dl>\n");
    }
    text
}
