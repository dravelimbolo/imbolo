//! Accueil, fichiers publics et choix du thème.

use askama::Template;
use axum::Form;
use axum::extract::{Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Redirect, Response};
use imbolo_runtime::Result;
use imbolo_runtime::access::cookie::preference;
use imbolo_runtime::access::{Access, Routes};
use imbolo_runtime::page::{Count, Frame, ICONS, Page, Visit, go_to};

use crate::journal::{self, Recent};
use crate::shell::{Item, LIGHT, Shell, THEME};
use crate::{Admin, OPEN, PATH};

/// Nombre de ressources au-delà duquel l'accueil propose une recherche.
const SEARCHABLE: usize = 10;
/// Ajouts proposés à l'accueil.
const ADDITIONS: usize = 4;
const YEAR: u64 = 365 * 24 * 60 * 60;

#[derive(Template)]
#[template(path = "accueil.html")]
struct Home {
    shell: Shell,
    groups: Vec<Counted>,
    search: String,
    /// Derniers éléments changés par la personne, absents d'une recherche.
    recent: Vec<Recent>,
    /// Vrai pour un projet qui n'a encore aucune ressource.
    is_new: bool,
}

impl Home {
    /// Une recherche ne sert qu'à un grand projet.
    fn has_search(&self) -> bool {
        let items = self.shell.menu.iter().map(|group| group.items.len());
        !self.search.is_empty() || items.sum::<usize>() > SEARCHABLE
    }

    /// Premiers ajouts possibles, dans l'ordre du menu.
    fn additions(&self) -> impl Iterator<Item = &Item> {
        let items = self.shell.menu.iter().flat_map(|group| &group.items);
        items.filter(|item| item.can_add).take(ADDITIONS)
    }
}

struct Counted {
    title: &'static str,
    items: Vec<(Item, Option<Count>)>,
}

pub(crate) fn routes() -> Routes<Admin> {
    const SVG: &str = "image/svg+xml";
    const SCRIPT: &str = "text/javascript; charset=utf-8";
    let file = |name: &str| format!("{PATH}/fichiers/{name}");
    Routes::new()
        .page(PATH, OPEN, home)
        // Choisir un thème ne montre ni ne change aucune donnée du projet.
        .action(&format!("{PATH}/theme"), Access::Public, theme)
        .asset(
            &file("administration.css"),
            "text/css; charset=utf-8",
            include_str!("../styles/administration.css"),
        )
        .asset(
            &file("mot-de-passe.js"),
            SCRIPT,
            include_str!("../scripts/mot-de-passe.js"),
        )
        .asset(
            &file("selection.js"),
            SCRIPT,
            include_str!("../scripts/selection.js"),
        )
        .asset(&file("code.js"), SCRIPT, include_str!("../scripts/code.js"))
        .asset(&file("icones.svg"), SVG, ICONS)
        .asset(
            &file("symbole.svg"),
            SVG,
            include_str!("../styles/imbolo-symbole.svg"),
        )
        .asset(
            &file("symbole-clair.svg"),
            SVG,
            include_str!("../styles/imbolo-symbole-clair.svg"),
        )
        .asset(
            &file("paysage.svg"),
            SVG,
            include_str!("../styles/paysage.svg"),
        )
        .asset(
            &file("paysage-nuit.svg"),
            SVG,
            include_str!("../styles/paysage-nuit.svg"),
        )
}

async fn home(
    State(admin): State<Admin>,
    Query(query): Query<Vec<(String, String)>>,
    visit: Visit,
    shell: Shell,
) -> Response {
    let search = query.into_iter().find(|(name, _)| name == "q");
    let search = search
        .map(|(_, text)| text.trim().to_owned())
        .unwrap_or_default();
    let found = |item: &&Item| matches(&shell.frame, item.title, &search);
    let items = shell
        .menu
        .iter()
        .flat_map(|group| &group.items)
        .filter(found);
    let items: Vec<_> = items.copied().collect();
    if let ([only], false) = (items.as_slice(), search.is_empty()) {
        return Redirect::to(only.page).into_response();
    }
    let paths: Vec<_> = items.iter().map(|item| item.api).collect();
    let mut counts = admin.0.site.counts(&visit, &paths).await.into_iter();
    let mut groups = Vec::new();
    for group in &shell.menu {
        let mut counted = Vec::new();
        for item in group.items.iter().filter(found) {
            counted.push((*item, counts.next().flatten()));
        }
        if !counted.is_empty() {
            groups.push(Counted {
                title: group.title,
                items: counted,
            });
        }
    }
    let recent = match search.is_empty() {
        true => journal::recent(&admin, &visit, &shell.frame).await,
        false => Vec::new(),
    };
    Page(Home {
        recent,
        shell,
        groups,
        search,
        is_new: admin.0.resources.is_empty(),
    })
    .into_response()
}

/// Sans tenir compte des majuscules ni des accents les plus courants.
fn matches(frame: &Frame, title: &str, search: &str) -> bool {
    plain(&frame.t(title)).contains(&plain(search))
}

fn plain(text: &str) -> String {
    let letters = text.to_lowercase();
    letters
        .chars()
        .map(|letter| match letter {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

async fn theme(Form(fields): Form<Vec<(String, String)>>) -> Result<Response> {
    let value = |name: &str| {
        let found = fields.iter().find(|(known, _)| known == name);
        found.map_or("", |(_, value)| value.as_str())
    };
    let chosen = (value("theme") == LIGHT).then_some(LIGHT);
    let cookie = preference(THEME, chosen, YEAR);
    let mut response = go_to(value("retour"))?.into_response();
    response
        .headers_mut()
        .extend(cookie.map(|cookie| (header::SET_COOKIE, cookie)));
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trouve_une_ressource_sans_ses_accents() {
        let frame = Frame::default();
        assert!(matches(&frame, "Catégories", "categ"));
        assert!(matches(&frame, "Catégories", ""));
        assert!(!matches(&frame, "Produits", "categ"));
    }
}
