//! Grille des droits, commune aux comptes et aux groupes.

use imbolo_runtime::Result;
use imbolo_runtime::input::FormState;
use imbolo_runtime::page::Visit;
use serde::Deserialize;

use crate::Admin;

/// Colonnes de la grille. Un autre droit s'affiche dans une colonne à part.
const ACTIONS: [&str; 4] = ["voir", "ajouter", "modifier", "supprimer"];

/// Élément de l'application et les droits que son code exige.
#[derive(Deserialize)]
pub(crate) struct Scope {
    title: String,
    permissions: Vec<String>,
}

/// Case d'un droit. Son nom de champ est aussi celui que `chosen` relit.
pub(crate) struct Right {
    pub(crate) field: String,
    /// Dernier mot du droit, comme `voir`.
    pub(crate) action: String,
    pub(crate) is_checked: bool,
    /// Vrai si un groupe donne déjà ce droit.
    pub(crate) is_inherited: bool,
}

/// Ligne de la grille.
pub(crate) struct Row {
    pub(crate) title: String,
    /// Une case par action, ou rien si le code n'exige pas ce droit.
    pub(crate) usual: Vec<Option<Right>>,
    pub(crate) others: Vec<Right>,
}

/// Grille affichée.
pub(crate) struct Grid {
    pub(crate) rows: Vec<Row>,
    /// Vrai si la grille a besoin de sa dernière colonne.
    pub(crate) has_others: bool,
}

/// Droits que l'application connaît.
pub(crate) async fn scopes(admin: &Admin, visit: &Visit) -> Result<Vec<Scope>> {
    let answer = admin.0.site.read(visit, "/auth/droits").await?;
    Ok(serde_json::from_value(answer.content).unwrap_or_default())
}

/// Prépare la grille. `inherited` contient les droits reçus des groupes.
pub(crate) fn grid(scopes: &[Scope], form: &FormState, inherited: &[String]) -> Grid {
    let right = |permission: &String| {
        let field = field(permission);
        Right {
            is_checked: form.is_checked(&field),
            field,
            action: permission.rsplit('.').next().unwrap_or_default().to_owned(),
            is_inherited: inherited.contains(permission),
        }
    };
    let rows = scopes.iter().map(|scope| {
        let mut rights: Vec<_> = scope.permissions.iter().map(right).collect();
        let usual = ACTIONS.map(|action| {
            let place = rights.iter().position(|right| right.action == action)?;
            Some(rights.remove(place))
        });
        Row {
            title: scope.title.clone(),
            usual: usual.into(),
            others: rights,
        }
    });
    let rows: Vec<_> = rows.collect();
    Grid {
        has_others: rows.iter().any(|row| !row.others.is_empty()),
        rows,
    }
}

fn field(permission: &str) -> String {
    format!("droit:{permission}")
}

/// Cases à cocher pour ces droits.
pub(crate) fn checked(permissions: &[String]) -> impl Iterator<Item = (String, &'static str)> {
    permissions.iter().map(|name| (field(name), "on"))
}

/// Droits cochés. Seuls ceux de l'application sont lus : aucun autre ne peut être ajouté.
pub(crate) fn chosen(scopes: &[Scope], form: &FormState) -> Vec<String> {
    let known = scopes.iter().flat_map(|scope| &scope.permissions);
    let chosen = known.filter(|permission| form.is_checked(&field(permission)));
    chosen.cloned().collect()
}
