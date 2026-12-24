//! Gabarits à la syntaxe de Vue, traduits pour Askama pendant la compilation.
//!
//! Askama garde la vérification des variables et la protection du HTML. Rien ne s'exécute
//! dans le navigateur : ce n'est pas Vue.

mod component;
mod error;
mod expression;
mod fields;
mod names;
mod parse;
mod render;

use std::path::Path;

use proc_macro::{Literal, TokenStream, TokenTree};

use crate::error::Problem;

/// Affiche une structure avec un gabarit rangé dans le dossier `templates` de la crate.
///
/// ```ignore
/// #[imbolo_template::vue("produit/liste.vue.html")]
/// struct ListPage {
///     items: Vec<Product>,
/// }
/// ```
#[proc_macro_attribute]
pub fn vue(arguments: TokenStream, item: TokenStream) -> TokenStream {
    let mut output = expand(&arguments, &item).unwrap_or_else(|message| {
        let message = Literal::string(&message);
        (
            parsed(&format!("::core::compile_error!({message});")),
            TokenStream::new(),
        )
    });
    output.0.extend(item);
    output.0.extend(output.1);
    output.0
}

/// Rend ce qui se place avant la structure, puis après elle.
fn expand(
    arguments: &TokenStream,
    item: &TokenStream,
) -> Result<(TokenStream, TokenStream), String> {
    let name = file_name(arguments)
        .ok_or("indiquer le gabarit : #[imbolo_template::vue(\"dossier/page.vue.html\")]")?;
    let root = std::env::var("CARGO_MANIFEST_DIR").map_err(|error| error.to_string())?;
    let relative = Path::new("templates").join(&name);
    let path = Path::new(&root).join(&relative);
    let relative = relative.display();
    let text = std::fs::read_to_string(&path).map_err(|error| format!("{relative} : {error}"))?;
    let source = translate(&text, fields::names(item).as_deref()).map_err(|problem| {
        let (line, column) = problem.position(&text);
        format!("{relative}:{line}:{column} : {}", problem.message)
    })?;
    let (source, path) = (
        Literal::string(&source),
        Literal::string(&path.to_string_lossy()),
    );
    Ok((
        parsed(&format!(
            "#[derive(::askama::Template)] #[template(source = {source}, ext = \"html\")]"
        )),
        // Cargo compile de nouveau la page quand son gabarit change.
        parsed(&format!("const _: &[u8] = ::core::include_bytes!({path});")),
    ))
}

/// Sans `fields`, les noms sont laissés au compilateur.
fn translate(text: &str, fields: Option<&[String]>) -> Result<String, Problem> {
    let nodes = parse::parse(text)?;
    let source = render::document(&nodes)?;
    if let Some(fields) = fields {
        names::check(&nodes, fields)?;
    }
    Ok(source)
}

fn file_name(arguments: &TokenStream) -> Option<String> {
    let mut tokens = arguments.clone().into_iter();
    let (Some(TokenTree::Literal(literal)), None) = (tokens.next(), tokens.next()) else {
        return None;
    };
    let text = literal.to_string();
    let name = text.strip_prefix('"')?.strip_suffix('"')?;
    (!name.contains('\\')).then(|| name.to_owned())
}

/// Le texte vient de cette crate : il est toujours du Rust valide.
fn parsed(text: &str) -> TokenStream {
    text.parse().unwrap_or_default()
}

#[cfg(test)]
mod tests;
