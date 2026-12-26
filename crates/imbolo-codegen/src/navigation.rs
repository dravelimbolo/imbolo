//! Menu des pages, déduit des écrans présents dans les modules.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use imbolo_manifest::{CodeStyle, Manifest};
use syn::{Expr, Item, Lit};

use crate::module::layer_file;
use crate::topology::IDENTITY_MODULE;
use crate::wiring::HEADER;
use crate::{CodegenError, administration, contract, permissions};

pub(crate) const PATH: &str = "interface/templates/generated/navigation.html";
/// Au-delà, les rubriques passent sous « Plus » : un menu court se lit d'un regard.
const VISIBLE: usize = 5;
/// Lien vers l'espace ajouté par `fw add admin`, qui mène aussi aux comptes.
const SPACE: &str = r#"{% if frame.can("administration.ouvrir") %}
    <a class="outil" href="/administration" title="{{ frame.t("Administration") }}"{% if frame.is_current("/administration") %} aria-current="page"{% endif %}><svg class="icone" aria-hidden="true"><use href="/icones.svg#settings"/></svg><span class="lu">{{ frame.t("Administration") }}</span></a>
{% endif %}
"#;
const ACCOUNTS: &str = r#"{% if frame.is_signed_in() %}
    <a class="outil" href="/auth/pages/compte" title="{{ frame.t("Mon compte") }}"{% if frame.is_current("/auth/pages/compte") %} aria-current="page"{% endif %}><svg class="icone" aria-hidden="true"><use href="/icones.svg#user-round"/></svg><span class="lu">{{ frame.t("Mon compte") }}</span></a>
    <form method="post" action="/auth/pages/deconnexion"><button class="outil" type="submit" title="{{ frame.t("Se déconnecter") }}"><svg class="icone" aria-hidden="true"><use href="/icones.svg#log-out"/></svg><span class="lu">{{ frame.t("Se déconnecter") }}</span></button></form>
{% else %}
    <a href="/auth/pages/connexion"{% if frame.is_current("/auth/pages/connexion") %} aria-current="page"{% endif %}><svg class="icone" aria-hidden="true"><use href="/icones.svg#user-round"/></svg>{{ frame.t("Se connecter") }}</a>
{% endif %}
"#;

/// Écran d'une ressource.
pub(crate) struct Screen {
    /// Chemin des pages dans le module.
    path: String,
    /// Chemin de l'API dans le module.
    api: String,
    pub(crate) title: String,
    /// Dessin choisi par le projet, vide sinon.
    icon: String,
    reader: Reader,
}

/// Personnes qui peuvent lire une ressource, donc voir son lien.
enum Reader {
    Everyone,
    Member,
    Role(String),
    Permission(String),
}

/// Indique si le projet a des pages de connexion.
pub(crate) fn has_accounts(root: &Path) -> bool {
    let pages = format!("modules/{IDENTITY_MODULE}/src/pages.rs");
    root.join(pages).is_file()
}

/// Indique si `fw add dashboard` a été utilisé.
pub(crate) fn has_dashboard(root: &Path) -> bool {
    root.join("interface/src/dashboard.rs").is_file()
}

/// Ressources du tableau de bord, y compris celles des modules extraits.
pub(crate) fn entries(root: &Path, manifest: &Manifest) -> Result<String, CodegenError> {
    let mut entries = String::new();
    for (module, screen) in screens(root, manifest)? {
        let page = format!("/{module}{}", screen.path);
        let api = format!("/{module}{}", screen.api);
        let title = &screen.title;
        let _ = write!(
            entries,
            "Entry {{ title: {title:?}, page: {page:?}, api: {api:?} }},"
        );
    }
    Ok(entries)
}

fn screens<'a>(
    root: &Path,
    manifest: &'a Manifest,
) -> Result<Vec<(&'a str, Screen)>, CodegenError> {
    let style = manifest.architecture().code;
    let mut screens = Vec::new();
    for (module, content) in manifest.modules() {
        for resource in &content.resources {
            let screen = screen(root, module, style, resource)?;
            screens.extend(screen.map(|screen| (module.as_str(), screen)));
        }
    }
    Ok(screens)
}

/// Titres des écrans d'un module, avec leur fichier et leur ligne.
pub(crate) fn titles(
    root: &Path,
    module: &str,
    manifest: &Manifest,
) -> Result<Vec<(PathBuf, usize, String)>, CodegenError> {
    let style = manifest.architecture().code;
    let resources = manifest.modules().get(module);
    let resources = resources.into_iter().flat_map(|module| &module.resources);
    let mut titles = Vec::new();
    for resource in resources {
        let name = format!("{resource}_pages");
        let Some(path) = layer_file(root, module, style, |layout| layout.http, &name) else {
            continue;
        };
        let text =
            std::fs::read_to_string(root.join(&path)).map_err(|source| CodegenError::Io {
                path: path.clone(),
                source,
            })?;
        let line = text.lines().position(|line| line.contains("const TITLE"));
        let title = constant(&contract::parse(root, &path)?, "TITLE");
        titles.extend(title.map(|title| (path, line.unwrap_or_default() + 1, title)));
    }
    Ok(titles)
}

/// Lit les pages d'une ressource, ou `None` si elle n'a que son API.
pub(crate) fn screen(
    root: &Path,
    module: &str,
    style: CodeStyle,
    resource: &str,
) -> Result<Option<Screen>, CodegenError> {
    let find = |name: &str| layer_file(root, module, style, |layout| layout.http, name);
    let pages = find(&format!("{resource}_pages"));
    let (Some(file), Some(api)) = (pages, find(resource)) else {
        return Ok(None);
    };
    let syntax = contract::parse(root, &file)?;
    let text = |name| {
        constant(&syntax, name).ok_or_else(|| CodegenError::Unsupported {
            path: file.clone(),
            message: format!("la constante {name} doit être un texte"),
        })
    };
    let api_path = api;
    let api = contract::parse(root, &api_path)?;
    Ok(Some(Screen {
        path: text("PATH")?,
        // Absente des pages écrites avant elle.
        icon: constant(&syntax, "ICON").unwrap_or_default(),
        api: constant(&api, "PATH").ok_or_else(|| CodegenError::Unsupported {
            path: api_path,
            message: "la constante PATH doit être un texte".to_owned(),
        })?,
        title: text("TITLE")?,
        reader: reader(&api),
    }))
}

pub(crate) fn expression<'a>(syntax: &'a syn::File, name: &str) -> Option<&'a Expr> {
    syntax.items.iter().find_map(|item| match item {
        Item::Const(constant) if constant.ident == name => Some(&*constant.expr),
        _ => None,
    })
}

pub(crate) fn constant(syntax: &syn::File, name: &str) -> Option<String> {
    match expression(syntax, name)? {
        Expr::Lit(literal) => match &literal.lit {
            Lit::Str(text) => Some(text.value()),
            _ => None,
        },
        _ => None,
    }
}

/// Une règle inconnue montre le lien aux personnes connectées : l'API garde le dernier mot.
fn reader(api: &syn::File) -> Reader {
    match expression(api, "READ") {
        Some(Expr::Path(rule)) => match rule.path.segments.last() {
            Some(last) if last.ident == "Public" => Reader::Everyone,
            _ => Reader::Member,
        },
        Some(Expr::Call(rule)) => match permissions::rule(rule) {
            Some((name, text)) if name == "Permission" && permissions::scope(&text).is_some() => {
                Reader::Permission(text)
            }
            Some((name, text)) if name == "Role" && text.chars().all(is_role) => Reader::Role(text),
            _ => Reader::Member,
        },
        _ => Reader::Member,
    }
}

fn is_role(letter: char) -> bool {
    letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '_'
}

pub(crate) fn render(root: &Path, manifest: &Manifest) -> Result<String, CodegenError> {
    let mut links = Vec::new();
    if has_dashboard(root) {
        links.push(anchor(
            "/tableau-de-bord",
            "Tableau de bord",
            "layout-dashboard",
        ));
    }
    let screens = screens(root, manifest)?;
    links.extend(screens.iter().map(|(module, screen)| link(module, screen)));
    let mut tools = String::new();
    if administration::is_installed(root) {
        tools += SPACE;
    }
    if has_accounts(root) {
        tools += ACCOUNTS;
    }
    if links.is_empty() && tools.is_empty() {
        return Ok(format!("{{# {HEADER} #}}\n"));
    }
    // Un seul lien caché ne mérite pas un menu.
    let split = if links.len() > VISIBLE + 1 {
        VISIBLE
    } else {
        links.len()
    };
    let (shown, hidden) = links.split_at(split);
    let mut sections = shown.concat();
    if !hidden.is_empty() {
        let _ = write!(
            sections,
            "  <details class=\"plus\">\n  <summary>{{{{ frame.t(\"Plus\") }}}}<svg class=\"icone\" aria-hidden=\"true\"><use href=\"/icones.svg#chevron-down\"/></svg></summary>\n  <div>\n{}  </div>\n  </details>\n",
            hidden.concat()
        );
    }
    Ok(format!(
        "{{# {HEADER} #}}\n<nav class=\"navigation\" aria-label=\"{{{{ frame.t(\"Menu principal\") }}}}\">\n  <div class=\"rubriques\">\n{sections}  </div>\n  <div class=\"outils\">\n{tools}  </div>\n</nav>\n"
    ))
}

fn anchor(path: &str, title: &str, icon: &str) -> String {
    let path = escape(path);
    let (title, icon) = (format!("{title:?}"), format!("{icon:?}"));
    format!(
        "  <a href=\"{path}\"{{% if frame.is_current(\"{path}\") %}} aria-current=\"page\"{{% endif %}}><svg class=\"icone\" aria-hidden=\"true\"><use href=\"/icones.svg#{{{{ frame.resource_icon({icon}, {title}) }}}}\"/></svg>{{{{ frame.t({title}) }}}}</a>\n"
    )
}

/// Un écran réservé n'apparaît qu'aux personnes qui peuvent le lire.
fn link(module: &str, screen: &Screen) -> String {
    let link = anchor(
        &format!("/{module}{}", screen.path),
        &screen.title,
        &screen.icon,
    );
    let condition = match &screen.reader {
        Reader::Everyone => return link,
        Reader::Member => "is_signed_in()".to_owned(),
        Reader::Role(role) => format!("has_role({role:?})"),
        Reader::Permission(permission) => format!("can({permission:?})"),
    };
    format!("  {{% if frame.{condition} %}}\n{link}  {{% endif %}}\n")
}

/// Le chemin est écrit par le développeur : il ne doit former ni balise ni instruction.
fn escape(text: &str) -> String {
    let mut escaped = String::new();
    for letter in text.chars() {
        match letter {
            '&' | '<' | '>' | '"' | '\'' | '{' | '}' | '\\' => {
                let _ = write!(escaped, "&#{};", u32::from(letter));
            }
            _ => escaped.push(letter),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_titre_ne_forme_ni_balise_ni_instruction() {
        assert_eq!(
            escape("<b>{{ x }}</b> été"),
            "&#60;b&#62;&#123;&#123; x &#125;&#125;&#60;/b&#62; été"
        );
    }
}
