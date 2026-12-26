//! Description des ressources pour l'espace d'administration, lue dans leur code.
//!
//! Le code reste la seule source : un champ ajouté à la main dans la demande de l'API apparaît
//! dans le formulaire dès que `fw` met le câblage à jour.

use std::path::Path;

use imbolo_manifest::{CodeStyle, Manifest};
use proc_macro2::{Literal, TokenStream};
use quote::{ToTokens, quote};
use syn::visit::{self, Visit};
use syn::{Expr, Fields, GenericArgument, ImplItemConst, Item, Lit, PathArguments, Type};

use crate::description::{self, FIELD, HINT, LABEL, LINK, LINKS, RESOURCE, after, comments};
use crate::module::layer_file;
use crate::wiring::HEADER;
use crate::{CodegenError, contract, navigation, permissions};

/// Droit d'ouvrir l'espace, le même que dans `imbolo-admin`.
pub(crate) const PERMISSION: &str = "administration.ouvrir";
/// Paramètres d'une liste qui ne sont pas des filtres.
const LIST: [&str; 3] = ["page", "size", "sort"];

/// Indique si `fw add admin` a été utilisé.
pub(crate) fn is_installed(root: &Path) -> bool {
    root.join("interface/src/administration.rs").is_file()
}

/// Fichier qui décrit toutes les ressources, y compris celles des modules extraits.
pub(crate) fn render(root: &Path, manifest: &Manifest) -> Result<String, CodegenError> {
    let style = manifest.architecture().code;
    let mut resources = Vec::new();
    for (module, content) in manifest.modules() {
        for name in &content.resources {
            resources.extend(resource(root, module, style, name)?);
        }
    }
    let code = quote! {
        pub const RESOURCES: &[Resource] = &[#(#resources),*];
    };
    // Une constante absente des ressources laisserait un import inutile.
    let imports = if resources.is_empty() {
        "use imbolo_admin::Resource;"
    } else {
        "use imbolo_admin::{Field, Kind, Resource, Rules};\nuse imbolo_runtime::access::Access;"
    };
    Ok(format!(
        "//! Ressources de l'espace d'administration. {HEADER}\n\n{imports}\n\n{code}\n"
    ))
}

/// Noms des ressources de l'espace, comme `catalogue.produits`, à la façon de [`render`].
///
/// # Errors
///
/// Renvoie une erreur si le code d'une ressource est illisible.
pub fn names(root: &Path, manifest: &Manifest) -> Result<Vec<String>, CodegenError> {
    let style = manifest.architecture().code;
    let mut names = Vec::new();
    for (module, content) in manifest.modules() {
        for name in &content.resources {
            let Some(path) = layer_file(root, module, style, |layout| layout.http, name) else {
                continue;
            };
            let api = contract::parse(root, &path)?;
            let place = navigation::constant(&api, "PATH");
            names.extend(place.map(|place| key(module, &place)));
        }
    }
    Ok(names)
}

fn key(module: &str, place: &str) -> String {
    format!("{module}.{}", place.trim_start_matches('/'))
}

/// Rend `None` si l'API est écrite autrement que par `fw` : aucun formulaire ne peut s'en déduire.
fn resource(
    root: &Path,
    module: &str,
    style: CodeStyle,
    name: &str,
) -> Result<Option<TokenStream>, CodegenError> {
    let Some(path) = layer_file(root, module, style, |layout| layout.http, name) else {
        return Ok(None);
    };
    let api = contract::parse(root, &path)?;
    let Some(place) = navigation::constant(&api, "PATH") else {
        return Ok(None);
    };
    let response = body(&api, "Response");
    let answer = response
        .as_ref()
        .map_or_else(Vec::new, |(_, fields)| fields.clone());
    let read_only = || response.map(|(attributes, fields)| (attributes, shown(&fields)));
    let Some(request) = body(&api, "Request").or_else(read_only) else {
        return Ok(None);
    };
    let fields = request.1.iter().map(|field| read(field, &answer));
    let files = answer.iter().filter(|field| is_file(field)).map(file);
    let fields: Vec<_> = fields.chain(files).collect();
    let names: Vec<_> = fields.iter().map(|field| field.name.as_str()).collect();
    let criteria =
        body(&api, "Query").map_or_else(Vec::new, |(_, fields)| criteria(&fields, &names));
    let sorts = sorts(root, module, style, name)?;
    let title = title(root, module, style, name, request.0, &place)?;
    let group = label(module);
    let api_path = format!("/{module}{place}");
    let page = format!("/administration{api_path}");
    let key = key(module, &place);
    let rule = |name| rule(&api, name);
    let (read, create, update, delete) =
        (rule("READ"), rule("CREATE"), rule("UPDATE"), rule("DELETE"));
    Ok(Some(quote! {
        Resource {
            name: #key,
            group: #group,
            title: #title,
            page: #page,
            api: #api_path,
            access: Rules { read: #read, create: #create, update: #update, delete: #delete },
            fields: &[#(#fields),*],
            sorts: &[#(#sorts),*],
            criteria: &[#(#criteria),*],
        }
    }))
}

type Body<'a> = (&'a [syn::Attribute], Vec<&'a syn::Field>);

/// Description et champs de la première structure dont le nom finit ainsi.
fn body<'a>(api: &'a syn::File, suffix: &str) -> Option<Body<'a>> {
    api.items.iter().find_map(|item| match item {
        Item::Struct(item) if item.ident.to_string().ends_with(suffix) => match &item.fields {
            Fields::Named(fields) => Some((item.attrs.as_slice(), fields.named.iter().collect())),
            _ => None,
        },
        _ => None,
    })
}

/// Champ prêt à être écrit dans le code généré.
struct Field {
    name: String,
    label: String,
    hint: String,
    initial: String,
    kind: TokenStream,
    is_required: bool,
    minimum: Option<i64>,
    maximum: Option<i64>,
}

impl ToTokens for Field {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Self {
            name,
            label,
            hint,
            initial,
            kind,
            is_required,
            ..
        } = self;
        let limit = |limit: Option<i64>| match limit {
            Some(limit) => {
                let limit = Literal::i64_unsuffixed(limit);
                quote!(Some(#limit))
            }
            None => quote!(None),
        };
        let (minimum, maximum) = (limit(self.minimum), limit(self.maximum));
        tokens.extend(quote! {
            Field {
                name: #name,
                label: #label,
                hint: #hint,
                initial: #initial,
                kind: #kind,
                is_required: #is_required,
                minimum: #minimum,
                maximum: #maximum,
            }
        });
    }
}

fn read(field: &syn::Field, answer: &[&syn::Field]) -> Field {
    let name = name_of(field);
    let comments = comments(&field.attrs);
    let written = after(&comments, FIELD).unwrap_or_default();
    let mut parts = written.split(',');
    let shape = parts.next().unwrap_or_default();
    let attributes: Vec<_> = parts.filter_map(|part| part.split_once('=')).collect();
    let attribute = |wanted: &str| {
        let found = attributes.iter().find(|(name, _)| *name == wanted);
        found.map(|(_, value)| *value)
    };
    let (ty, is_required) = match argument(&field.ty, "Option") {
        Some(inner) => (inner, false),
        None => (&field.ty, true),
    };
    let link = |suffix: &str, start: &str| {
        let base = name.strip_suffix(suffix)?;
        after(&comments, start)?;
        // Le nom de l'élément lié est à côté de son identifiant dans la réponse.
        let is_shown = answer.iter().any(|field| name_of(field) == base);
        is_shown.then(|| base.to_owned())
    };
    let (kind, base) = if let Some(base) = link("_ids", LINKS) {
        (quote!(Kind::Links(#base)), base)
    } else if let Some(base) = link("_id", LINK) {
        (quote!(Kind::Link(#base)), base)
    } else {
        (kind(ty, shape), name.clone())
    };
    Field {
        label: after(&comments, LABEL).map_or_else(|| label(&base), ToOwned::to_owned),
        hint: after(&comments, HINT).unwrap_or_default().to_owned(),
        initial: attribute("default").unwrap_or_default().to_owned(),
        kind,
        is_required,
        minimum: attribute("min").and_then(|limit| limit.parse().ok()),
        maximum: attribute("max").and_then(|limit| limit.parse().ok()),
        name,
    }
}

fn kind(ty: &Type, shape: &str) -> TokenStream {
    let Some(name) = last(ty) else {
        return quote!(Kind::Unknown);
    };
    match name.as_str() {
        "String" => text(shape),
        "i64" => quote!(Kind::Integer),
        "bool" => quote!(Kind::Boolean),
        "Date" => quote!(Kind::Date),
        "Time" => quote!(Kind::Time),
        "Instant" => quote!(Kind::Instant),
        "Decimal" => scale(ty).map_or_else(
            || quote!(Kind::Unknown),
            |scale| quote!(Kind::Decimal(#scale)),
        ),
        _ => quote!(Kind::Unknown),
    }
}

/// Un commentaire modifié à la main rend un texte simple.
fn text(shape: &str) -> TokenStream {
    if let Some(values) = shape.strip_prefix("choice=") {
        let values = values.split('/');
        return quote!(Kind::Choice(&[#(#values),*]));
    }
    match shape {
        "longtext" => quote!(Kind::LongText),
        "email" => quote!(Kind::Email),
        "url" => quote!(Kind::Url),
        "phone" => quote!(Kind::Phone),
        "color" => quote!(Kind::Color),
        "slug" => quote!(Kind::Slug),
        _ => quote!(Kind::Text),
    }
}

fn is_file(field: &syn::Field) -> bool {
    argument(&field.ty, "Option").and_then(last).as_deref() == Some("FileInfo")
}

fn file(field: &&syn::Field) -> Field {
    let name = name_of(field);
    let comments = comments(&field.attrs);
    Field {
        label: after(&comments, LABEL).map_or_else(|| label(&name), ToOwned::to_owned),
        hint: String::new(),
        initial: String::new(),
        kind: quote!(Kind::File),
        is_required: false,
        minimum: None,
        maximum: None,
        name,
    }
}

fn name_of(field: &syn::Field) -> String {
    let name = field.ident.as_ref().map(ToString::to_string);
    name.unwrap_or_default().trim_start_matches("r#").to_owned()
}

/// Dernier nom d'un type : `Date` pour `imbolo_runtime::time::Date`.
fn last(ty: &Type) -> Option<String> {
    match ty {
        Type::Path(path) => Some(path.path.segments.last()?.ident.to_string()),
        _ => None,
    }
}

fn generic<'a>(ty: &'a Type, name: &str) -> Option<&'a GenericArgument> {
    let Type::Path(path) = ty else { return None };
    let segment = path.path.segments.last()?;
    match &segment.arguments {
        PathArguments::AngleBracketed(arguments) if segment.ident == name => arguments.args.first(),
        _ => None,
    }
}

fn argument<'a>(ty: &'a Type, name: &str) -> Option<&'a Type> {
    match generic(ty, name)? {
        GenericArgument::Type(inner) => Some(inner),
        _ => None,
    }
}

fn scale(ty: &Type) -> Option<Literal> {
    let text = generic(ty, "Decimal")?.to_token_stream().to_string();
    text.parse().ok().map(Literal::u32_unsuffixed)
}

/// Recherche et filtres : seuls ceux qui portent sur un champ se présentent bien.
fn criteria(query: &[&syn::Field], fields: &[&str]) -> Vec<String> {
    let names = query.iter().map(|field| name_of(field));
    names
        .filter(|name| !LIST.contains(&name.as_str()))
        .filter(|name| name == "search" || fields.contains(&name.as_str()))
        .collect()
}

/// Noms de la constante `ALL` du modèle, la même liste que vérifie l'API.
fn sorts(
    root: &Path,
    module: &str,
    style: CodeStyle,
    name: &str,
) -> Result<Vec<String>, CodegenError> {
    let Some(path) = layer_file(root, module, style, |layout| layout.model, name) else {
        return Ok(Vec::new());
    };
    let mut reader = Sorts::default();
    reader.visit_file(&contract::parse(root, &path)?);
    Ok(reader.0)
}

#[derive(Default)]
struct Sorts(Vec<String>);

impl<'a> Visit<'a> for Sorts {
    fn visit_impl_item_const(&mut self, constant: &'a ImplItemConst) {
        if constant.ident == "ALL"
            && let Expr::Array(columns) = &constant.expr
        {
            let names = columns.elems.iter().filter_map(|column| match column {
                Expr::Tuple(column) => string(column.elems.first()?),
                _ => None,
            });
            self.0.extend(names);
        }
        visit::visit_impl_item_const(self, constant);
    }
}

fn string(expression: &Expr) -> Option<String> {
    match expression {
        Expr::Lit(literal) => match &literal.lit {
            Lit::Str(text) => Some(text.value()),
            _ => None,
        },
        _ => None,
    }
}

/// Titre des pages du projet, sinon celui choisi avec `--label`, sinon le chemin.
fn title(
    root: &Path,
    module: &str,
    style: CodeStyle,
    name: &str,
    request: &[syn::Attribute],
    place: &str,
) -> Result<String, CodegenError> {
    if let Some(screen) = navigation::screen(root, module, style, name)? {
        return Ok(screen.title);
    }
    let comments = description::comments(request);
    let chosen = after(&comments, RESOURCE).and_then(|names| names.split_once(" | "));
    let default = || label(place.trim_start_matches('/'));
    Ok(chosen.map_or_else(default, |(_, plural)| plural.to_owned()))
}

/// Champs d'une ressource qui n'a pas d'écriture. Le nom d'un lien s'affiche déjà avec lui.
fn shown<'a>(answer: &[&'a syn::Field]) -> Vec<&'a syn::Field> {
    let names: Vec<_> = answer.iter().map(|field| name_of(field)).collect();
    let is_link = |name: &str| {
        let mut links = [format!("{name}_id"), format!("{name}_ids")].into_iter();
        links.any(|link| names.contains(&link))
    };
    let fields = answer.iter().copied().filter(|field| {
        let name = name_of(field);
        name != "id" && !is_file(field) && !is_link(&name)
    });
    fields.collect()
}

/// Une règle écrite autrement demande une connexion : l'API garde le dernier mot.
/// Sans règle d'écriture, l'action n'existe pas.
fn rule(api: &syn::File, name: &str) -> TokenStream {
    // Avant les droits par ressource, une seule règle couvrait toutes les écritures.
    let found = navigation::expression(api, name);
    let found = found.or_else(|| {
        let is_write = name != "READ";
        is_write.then(|| navigation::expression(api, "WRITE"))?
    });
    match found {
        Some(Expr::Path(rule)) => match rule.path.segments.last() {
            Some(last) if last.ident == "Public" => quote!(Access::Public),
            _ => quote!(Access::Authenticated),
        },
        Some(Expr::Call(call)) => match permissions::rule(call) {
            Some((name, text)) if name == "Permission" => quote!(Access::Permission(#text)),
            Some((name, text)) if name == "Role" => quote!(Access::Role(#text)),
            _ => quote!(Access::Authenticated),
        },
        None if name != "READ" => quote!(Access::Nobody),
        _ => quote!(Access::Authenticated),
    }
}

/// Nom lisible : « Revu le » pour `revu_le`.
fn label(name: &str) -> String {
    let text = name.replace(['_', '-'], " ");
    let mut letters = text.chars();
    let first = letters.next().map(|letter| letter.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const API: &str = r#"
        pub(super) const READ: Access = Access::Permission("a.b.voir");
        const WRITE: Access = Access::Role("chef");
        struct LampeResponse { id: i64, marque: Option<String>, photo: Option<imbolo_runtime::file::FileInfo> }
        struct LampeRequest {
            /// Champ : choice=neuf/use,default=neuf.
            /// Libellé : État.
            etat: String,
            /// Champ : decimal,min=0,max=9.
            /// Aide : En euros.
            prix: Option<imbolo_runtime::decimal::Decimal<3>>,
            /// Identifiant de Marque.
            marque_id: i64,
            forme: Forme,
        }
        struct LampeQuery { page: u64, size: u64, search: String, sort: String, etat: Option<String>, autre: bool }
    "#;

    fn text(tokens: &impl ToTokens) -> String {
        tokens.to_token_stream().to_string().replace(' ', "")
    }

    #[test]
    fn lit_les_champs_et_leurs_attributs() {
        let api = syn::parse_file(API).unwrap();
        let (_, answer) = body(&api, "Response").unwrap();
        let (_, request) = body(&api, "Request").unwrap();
        let fields: Vec<_> = request.iter().map(|field| read(field, &answer)).collect();
        let shown: Vec<_> = fields
            .iter()
            .map(|field| (field.label.as_str(), text(&field.kind), field.is_required))
            .collect();
        let expected = [
            ("État", "Kind::Choice(&[\"neuf\",\"use\"])".to_owned(), true),
            ("Prix", "Kind::Decimal(3)".to_owned(), false),
            ("Marque", "Kind::Link(\"marque\")".to_owned(), true),
            ("Forme", "Kind::Unknown".to_owned(), true),
        ];
        assert_eq!(shown, expected);
        assert_eq!((fields[1].minimum, fields[1].maximum), (Some(0), Some(9)));
        assert_eq!(
            (fields[0].initial.as_str(), fields[1].hint.as_str()),
            ("neuf", "En euros")
        );
        assert_eq!(answer.iter().filter(|field| is_file(field)).count(), 1);
    }

    #[test]
    fn montre_sans_la_modifier_une_ressource_en_lecture_seule() {
        let api = syn::parse_file(
            r#"
            const READ: Access = Access::Permission("a.b.voir");
            struct VenteResponse {
                id: i64,
                total: i64,
                client_id: i64,
                client: Option<String>,
                photo: Option<imbolo_runtime::file::FileInfo>,
            }
        "#,
        )
        .unwrap();
        let (_, answer) = body(&api, "Response").unwrap();
        let names: Vec<_> = shown(&answer).into_iter().map(name_of).collect();
        assert_eq!(names, ["total", "client_id"]);
        for action in ["CREATE", "UPDATE", "DELETE"] {
            assert_eq!(text(&rule(&api, action)), "Access::Nobody");
        }
    }

    #[test]
    fn garde_les_regles_et_les_filtres_connus() {
        let api = syn::parse_file(API).unwrap();
        assert_eq!(
            text(&rule(&api, "READ")),
            "Access::Permission(\"a.b.voir\")"
        );
        assert_eq!(text(&rule(&api, "DELETE")), "Access::Role(\"chef\")");
        let (_, query) = body(&api, "Query").unwrap();
        assert_eq!(criteria(&query, &["etat"]), ["search", "etat"]);
    }
}
