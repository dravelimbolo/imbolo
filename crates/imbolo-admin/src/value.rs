//! Valeurs de l'API, telles qu'une personne les lit ou les corrige.

use std::hash::{DefaultHasher, Hash, Hasher};

use imbolo_runtime::file::FileInfo;
use imbolo_runtime::input::FormState;
use imbolo_runtime::page::Frame;
use imbolo_runtime::time::{Date, Instant, Zone};
use serde_json::Value;

use crate::resource::{Field, Kind, Resource};

/// Valeur affichée.
pub(crate) enum Cell {
    Empty,
    Text(String),
    /// Choix qui attend une action, d'après les réglages.
    Alert(String),
    /// Texte et adresse.
    Link(String, String),
    /// Couleur vérifiée, comme `#0f5c4a`.
    Color(String),
}

impl Cell {
    pub(crate) const fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }
}

/// Lit les valeurs d'une ressource dans la langue de la personne.
pub(crate) struct Reader<'a> {
    pub(crate) frame: &'a Frame,
    /// Mots choisis par le projet, pour chaque champ.
    pub(crate) choices: &'a [(&'static str, &'static [(&'static str, &'static str)])],
    /// Valeurs qui attendent une action, pour chaque champ.
    pub(crate) alerts: &'a [(&'static str, &'static [&'static str])],
}

impl Reader<'_> {
    /// Mot choisi par le projet, sinon la valeur rendue lisible.
    pub(crate) fn choice(&self, field: &Field, value: &str) -> String {
        let words = self.choices.iter().filter(|(name, _)| *name == field.name);
        let word = words
            .flat_map(|(_, words)| *words)
            .find(|(known, _)| *known == value);
        word.map_or_else(|| self.frame.choice(value), |(_, word)| self.frame.t(*word))
    }

    fn is_alert(&self, field: &Field, value: &Value) -> bool {
        let known = self.alerts.iter().filter(|(name, _)| *name == field.name);
        let mut values = known.flat_map(|(_, values)| *values);
        values.any(|known| value.as_str() == Some(known))
    }

    /// Valeur d'un champ dans une réponse de l'API.
    pub(crate) fn cell(&self, field: &Field, item: &Value) -> Cell {
        let frame = self.frame;
        let name = match field.kind {
            Kind::Link(shown) | Kind::Links(shown) => shown,
            _ => field.name,
        };
        let value = &item[name];
        let text = match field.kind {
            Kind::Boolean => value.as_bool().map(|value| frame.shown(value)),
            Kind::Date => parsed::<Date>(value).map(|date| frame.shown(date)),
            Kind::Instant => parsed::<Instant>(value).map(|moment| frame.shown(moment)),
            Kind::Decimal(_) => Some(plain(value).replace('.', &frame.decimal_mark())),
            Kind::Choice(_) => Some(plain(value))
                .filter(|text| !text.is_empty())
                .map(|text| self.choice(field, &text)),
            Kind::File => file(field, item).map(|file| file.name),
            _ => None,
        };
        let text = text.unwrap_or_else(|| plain(value));
        if text.is_empty() {
            return Cell::Empty;
        }
        match field.kind {
            Kind::Email => Cell::Link(format!("mailto:{text}"), text),
            Kind::Phone => Cell::Link(format!("tel:{}", text.replace(' ', "")), text),
            Kind::Url if text.starts_with("https://") || text.starts_with("http://") => {
                Cell::Link(text.clone(), text)
            }
            Kind::Choice(_) if self.is_alert(field, value) => Cell::Alert(text),
            Kind::Color if is_color(&text) => Cell::Color(text),
            _ => Cell::Text(text),
        }
    }
}

fn is_color(text: &str) -> bool {
    let digits = text.strip_prefix('#').unwrap_or_default();
    digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn parsed<T: std::str::FromStr>(value: &Value) -> Option<T> {
    value.as_str()?.parse().ok()
}

/// Texte d'une valeur simple. Les éléments d'une liste sont séparés par une virgule.
fn plain(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Array(values) => values.iter().map(plain).collect::<Vec<_>>().join(", "),
        other => other.to_string(),
    }
}

pub(crate) fn file(field: &Field, item: &Value) -> Option<FileInfo> {
    serde_json::from_value(item[field.name].clone()).ok()
}

/// Fin de l'adresse de l'élément. Un groupe n'a pas de numéro : son nom le désigne.
pub(crate) fn key(item: &Value) -> String {
    plain(item.get("id").unwrap_or(&item["name"]))
}

/// Nom de l'élément : son premier texte obligatoire, sinon son numéro.
pub(crate) fn title(resource: &Resource, item: &Value) -> String {
    let field = resource.fields.iter().find(|field| field.is_name());
    let text = field.map(|field| plain(&item[field.name]));
    text.filter(|text| !text.trim().is_empty())
        .unwrap_or_else(|| format!("#{}", plain(&item["id"])))
}

/// Formulaire rempli avec l'élément enregistré.
pub(crate) fn form(resource: &Resource, item: &Value, zone: &Zone) -> FormState {
    FormState::filled(
        resource
            .inputs()
            .map(|field| (field.name, input(field, item, zone))),
    )
}

/// Texte qu'une saisie attend. L'API relit les mêmes formes.
pub(crate) fn input(field: &Field, item: &Value, zone: &Zone) -> String {
    let value = &item[field.name];
    match (field.kind, value) {
        (Kind::Instant, _) => parsed(value).map_or_else(String::new, |moment| zone.input(moment)),
        (_, Value::Array(values)) => values.iter().map(plain).collect::<Vec<_>>().join(","),
        _ => plain(value),
    }
}

/// Liens dans un ordre fixe : l'API les rend dans celui de la base.
pub(crate) fn links(value: &Value) -> Vec<i64> {
    let values = value.as_array().into_iter().flatten();
    let mut ids: Vec<_> = values.filter_map(Value::as_i64).collect();
    ids.sort_unstable();
    ids
}

/// Empreinte de l'élément, pour savoir si quelqu'un l'a modifié entre-temps.
///
/// Elle évite un oubli, pas une attaque : la personne a déjà le droit de tout remplacer.
pub(crate) fn fingerprint(resource: &Resource, item: &Value) -> String {
    let mut hasher = DefaultHasher::new();
    for field in resource.inputs() {
        match field.kind {
            Kind::Links(_) => links(&item[field.name]).hash(&mut hasher),
            _ => item[field.name].to_string().hash(&mut hasher),
        }
    }
    format!("{:x}", hasher.finish())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const fn field(name: &'static str, kind: Kind) -> Field {
        Field {
            name,
            label: name,
            hint: "",
            initial: "",
            kind,
            is_required: true,
            minimum: None,
            maximum: None,
        }
    }

    fn text(kind: Kind, value: Value) -> String {
        let item = json!({ "champ": value });
        let reader = Reader {
            frame: &Frame::default(),
            choices: &[("champ", &[("epuise", "Épuisé")])],
            alerts: &[],
        };
        match reader.cell(&field("champ", kind), &item) {
            Cell::Empty => "vide".to_owned(),
            Cell::Text(text) | Cell::Alert(text) => text,
            Cell::Link(address, _) => format!("lien {address}"),
            Cell::Color(color) => format!("couleur {color}"),
        }
    }

    #[test]
    fn montre_chaque_nature_de_valeur() {
        for (kind, value, expected) in [
            (Kind::Text, json!("Lampe"), "Lampe"),
            (Kind::Text, json!(null), "vide"),
            (Kind::Integer, json!(12), "12"),
            (Kind::Decimal(2), json!("59.00"), "59,00"),
            (Kind::Boolean, json!(false), "Non"),
            (Kind::Date, json!("2026-07-14"), "14/07/2026"),
            (
                Kind::Instant,
                json!("2026-07-14T07:30:00Z"),
                "14/07/2026 07:30",
            ),
            (Kind::Choice(&["en_vente"]), json!("en_vente"), "En vente"),
            (Kind::Choice(&["epuise"]), json!("epuise"), "Épuisé"),
            (Kind::Links("champ"), json!(["a", "b"]), "a, b"),
            (Kind::Email, json!("a@b.fr"), "lien mailto:a@b.fr"),
            (Kind::Color, json!("#0f5c4a"), "couleur #0f5c4a"),
        ] {
            assert_eq!(text(kind, value.clone()), expected, "{kind:?} {value}");
        }
    }

    #[test]
    fn une_adresse_dangereuse_reste_un_texte() {
        assert_eq!(
            text(Kind::Url, json!("javascript:alert(1)")),
            "javascript:alert(1)"
        );
        assert_eq!(text(Kind::Color, json!("#fff\"/>")), "#fff\"/>");
    }

    #[test]
    fn l_empreinte_suit_les_valeurs_du_formulaire() {
        const FIELDS: &[Field] = &[field("nom", Kind::Text), field("photo", Kind::File)];
        let resource = Resource {
            fields: FIELDS,
            ..crate::tests_support::RESOURCE
        };
        let print = |item| fingerprint(&resource, &item);
        let first = print(json!({ "nom": "a", "photo": null }));
        assert_eq!(
            first,
            print(json!({ "nom": "a", "photo": { "name": "b" } }))
        );
        assert_ne!(first, print(json!({ "nom": "b", "photo": null })));
    }
}
