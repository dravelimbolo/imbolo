//! Menu des pages, déduit des écrans présents dans les modules.

use std::fmt::Write as _;
use std::path::Path;

use fw_manifest::{CodeStyle, Manifest};
use syn::{Expr, Item, Lit};

use crate::module::layer_file;
use crate::topology::IDENTITY_MODULE;
use crate::wiring::HEADER;
use crate::{CodegenError, contract};

pub(crate) const PATH: &str = "interface/templates/generated/navigation.html";
const ACCOUNTS: &str = r#"{% if frame.is_signed_in() %}
  <a class="compte" href="/auth/pages/compte"{% if frame.is_current("/auth/pages/compte") %} aria-current="page"{% endif %}>Mon compte</a>
  <form method="post" action="/auth/pages/deconnexion"><button class="bouton bouton-discret" type="submit">Se déconnecter</button></form>
{% else %}
  <a class="compte" href="/auth/pages/connexion"{% if frame.is_current("/auth/pages/connexion") %} aria-current="page"{% endif %}>Se connecter</a>
{% endif %}
"#;

/// Écran d'une ressource.
pub(crate) struct Screen {
    /// Chemin dans le module.
    path: String,
    title: String,
    /// Vrai si la lecture ne demande pas de connexion.
    is_public: bool,
}

/// Indique si le projet a des pages de connexion.
pub(crate) fn has_accounts(root: &Path) -> bool {
    let pages = format!("modules/{IDENTITY_MODULE}/src/pages.rs");
    root.join(pages).is_file()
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
    let api = contract::parse(root, &api)?;
    Ok(Some(Screen {
        path: text("PATH")?,
        title: text("TITLE")?,
        is_public: is_public(&api),
    }))
}

fn expression<'a>(syntax: &'a syn::File, name: &str) -> Option<&'a Expr> {
    syntax.items.iter().find_map(|item| match item {
        Item::Const(constant) if constant.ident == name => Some(&*constant.expr),
        _ => None,
    })
}

fn constant(syntax: &syn::File, name: &str) -> Option<String> {
    match expression(syntax, name)? {
        Expr::Lit(literal) => match &literal.lit {
            Lit::Str(text) => Some(text.value()),
            _ => None,
        },
        _ => None,
    }
}

fn is_public(api: &syn::File) -> bool {
    matches!(expression(api, "READ"), Some(Expr::Path(rule))
        if rule.path.segments.last().is_some_and(|last| last.ident == "Public"))
}

pub(crate) fn render(root: &Path, manifest: &Manifest) -> Result<String, CodegenError> {
    let style = manifest.architecture().code;
    let mut links = String::new();
    for (module, content) in manifest.modules() {
        for resource in &content.resources {
            if let Some(screen) = screen(root, module, style, resource)? {
                links += &link(module, &screen);
            }
        }
    }
    let accounts = if has_accounts(root) { ACCOUNTS } else { "" };
    if links.is_empty() && accounts.is_empty() {
        return Ok(format!("{{# {HEADER} #}}\n"));
    }
    Ok(format!(
        "{{# {HEADER} #}}\n<nav class=\"navigation\" aria-label=\"Menu principal\">\n{links}{accounts}</nav>\n"
    ))
}

/// Un écran réservé n'apparaît qu'aux personnes connectées.
fn link(module: &str, screen: &Screen) -> String {
    let path = escape(&format!("/{module}{}", screen.path));
    let title = escape(&screen.title);
    let link = format!(
        "  <a href=\"{path}\"{{% if frame.is_current(\"{path}\") %}} aria-current=\"page\"{{% endif %}}>{title}</a>\n"
    );
    if screen.is_public {
        return link;
    }
    let mut text = String::from("  {% if frame.is_signed_in() %}\n");
    let _ = writeln!(text, "{link}  {{% endif %}}");
    text
}

/// Le titre est écrit par le développeur : il ne doit former ni balise ni instruction.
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
