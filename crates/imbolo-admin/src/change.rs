//! Même valeur donnée à plusieurs éléments, comme un état ou une case.
//!
//! Chaque élément est relu puis renvoyé à l'API, l'un après l'autre : un refus n'arrête pas les
//! suivants, et les champs non choisis gardent leur valeur.

use askama::Template;
use axum::extract::{RawForm, RawQuery, State};
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse, Response};
use imbolo_runtime::access::Routes;
use imbolo_runtime::input::FormState;
use imbolo_runtime::page::{Frame, Page, Sent, Visit, done, go_to};
use imbolo_runtime::{Error, ErrorKind, Result};
use serde_json::{Map, Value};

use crate::bulk::{Chosen, ids, pairs};
use crate::input::Input;
use crate::resource::{Field, Kind, Resource};
use crate::shell::Shell;
use crate::{Here, OPEN, value};

#[derive(Template)]
#[template(path = "modification_groupee.html")]
struct ChangePage {
    shell: Shell,
    /// Adresse de la liste.
    list: &'static str,
    items: Vec<Chosen>,
    inputs: Vec<Input>,
    /// Raison pour laquelle rien n'est parti, vide sinon.
    error: &'static str,
    /// Nombre d'éléments déjà modifiés, après un refus partiel.
    done: usize,
}

pub(crate) fn routes(page: &str) -> Routes<Here> {
    let path = format!("{page}/modification-groupee");
    Routes::new()
        .page(&path, OPEN, choose)
        .action(&path, OPEN, change)
}

/// Champs dont une même valeur convient à plusieurs éléments.
fn fields(resource: &Resource) -> impl Iterator<Item = &'static Field> {
    let fields = resource.inputs();
    fields.filter(|field| matches!(field.kind, Kind::Choice(_) | Kind::Boolean))
}

/// Vrai si la personne peut modifier plusieurs éléments à la fois.
pub(crate) fn is_possible(resource: &Resource, frame: &Frame) -> bool {
    frame.allows(resource.access.update)
        && resource.unknown().is_none()
        && fields(resource).next().is_some()
}

/// Valeurs choisies. Un champ laissé vide ne change pas.
fn chosen_values(resource: &Resource, form: &FormState) -> Result<Vec<(&'static str, Value)>> {
    let mut values = Vec::new();
    for field in fields(resource) {
        let text = form.value(field.name);
        let value = match field.kind {
            _ if text.is_empty() => continue,
            Kind::Choice(known) if known.contains(&text) => text.into(),
            Kind::Boolean if matches!(text, "true" | "false") => (text == "true").into(),
            _ => return Err(Error::new(ErrorKind::Invalid, "formulaire incorrect")),
        };
        values.push((field.name, value));
    }
    Ok(values)
}

/// Élément complet à renvoyer, ou rien s'il a déjà ces valeurs.
///
/// Une modification remplace tout l'élément : chaque champ garde la valeur lue.
fn replaced(resource: &Resource, item: &Value, values: &[(&'static str, Value)]) -> Option<Value> {
    if values.iter().all(|(name, value)| item[*name] == *value) {
        return None;
    }
    let kept = resource.inputs();
    let kept = kept.map(|field| (field.name.to_owned(), item[field.name].clone()));
    let mut body: Map<String, Value> = kept.collect();
    for (name, value) in values {
        body.insert((*name).to_owned(), value.clone());
    }
    Some(Value::Object(body))
}

/// Raison du refus, avec le nom de chaque champ en cause.
fn reason(resource: &Resource, frame: &Frame, error: &Error) -> String {
    let fields = error.fields.iter().map(|(name, message)| {
        let label = resource.field(name).map_or(name.as_str(), |f| f.label);
        format!("{} : {}", frame.t(label), frame.t(message))
    });
    let fields: Vec<_> = fields.collect();
    if fields.is_empty() {
        return frame.t(&error.message);
    }
    fields.join(", ")
}

impl Here {
    fn changeable(&self, shell: &Shell) -> Result<()> {
        if is_possible(self.resource, &shell.frame) {
            return Ok(());
        }
        Err(Error::new(ErrorKind::Forbidden, "droit insuffisant"))
    }

    /// Page qui montre les éléments choisis et les valeurs à leur donner.
    async fn choice_page(
        &self,
        visit: &Visit,
        shell: Shell,
        ids: Vec<i64>,
        error: &'static str,
    ) -> Result<Response> {
        let mut items = Vec::new();
        for id in ids {
            items.extend(self.chosen(visit, id).await?);
        }
        if items.is_empty() {
            return Ok(go_to(self.resource.page)?.into_response());
        }
        let form = FormState::default();
        let mut inputs = Vec::new();
        for field in fields(self.resource) {
            let input = Input::read(
                &self.admin,
                self.resource,
                field,
                &form,
                visit,
                &shell.frame,
            );
            inputs.push(input.await?);
        }
        let status = if error.is_empty() {
            StatusCode::OK
        } else {
            StatusCode::UNPROCESSABLE_ENTITY
        };
        let page = ChangePage {
            shell,
            list: self.resource.page,
            items,
            inputs,
            error,
            done: 0,
        };
        Ok((status, Page(page)).into_response())
    }

    /// Modifie un élément. Un élément disparu ou déjà à jour ne compte pas.
    async fn give(
        &self,
        visit: &Visit,
        id: i64,
        values: &[(&'static str, Value)],
    ) -> std::result::Result<bool, (String, Error)> {
        let item = match self.item(visit, id).await {
            Ok(item) => item,
            Err(error) if error.kind == ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err((format!("#{id}"), error)),
        };
        let Some(body) = replaced(self.resource, &item, values) else {
            return Ok(false);
        };
        let path = format!("{}/{id}", self.resource.api);
        let site = &self.admin.0.site;
        match site.send(visit, Method::PUT, &path, Sent::Json(body)).await {
            Ok(_) => Ok(true),
            Err(error) => Err((value::title(self.resource, &item), error)),
        }
    }
}

async fn choose(
    State(here): State<Here>,
    RawQuery(query): RawQuery,
    visit: Visit,
    shell: Shell,
) -> Result<Response> {
    here.changeable(&shell)?;
    let ids = ids(query.unwrap_or_default().as_bytes())?;
    here.choice_page(&visit, shell, ids, "").await
}

async fn change(
    State(here): State<Here>,
    visit: Visit,
    shell: Shell,
    RawForm(body): RawForm,
) -> Result<Response> {
    here.changeable(&shell)?;
    let ids = ids(&body)?;
    let values = chosen_values(here.resource, &FormState::filled(pairs(&body)?))?;
    if values.is_empty() {
        let error = "Choisissez au moins une valeur.";
        return here.choice_page(&visit, shell, ids, error).await;
    }
    let mut done_count = 0;
    let mut refused = Vec::new();
    for id in ids {
        match here.give(&visit, id, &values).await {
            Ok(is_changed) => done_count += usize::from(is_changed),
            Err((title, error)) => refused.push(Chosen {
                id,
                title,
                problem: reason(here.resource, &shell.frame, &error),
            }),
        }
    }
    if refused.is_empty() {
        return Ok(done(here.resource.page, "modifie")?.into_response());
    }
    let page = ChangePage {
        shell,
        list: here.resource.page,
        items: refused,
        inputs: Vec::new(),
        error: "",
        done: done_count,
    };
    Ok((StatusCode::CONFLICT, Page(page)).into_response())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::tests_support::RESOURCE;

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

    const FIELDS: &[Field] = &[
        field("nom", Kind::Text),
        field("etat", Kind::Choice(&["neuf", "use"])),
        field("visible", Kind::Boolean),
        field("vu_le", Kind::Instant),
        field("tags_ids", Kind::Links("tags")),
        field("photo", Kind::File),
    ];

    #[test]
    fn garde_les_champs_non_choisis() {
        let resource = Resource {
            fields: FIELDS,
            ..RESOURCE
        };
        let item = json!({
            "id": 4, "nom": "Phare", "etat": "neuf", "visible": false,
            "vu_le": "2026-07-14T07:30:12Z", "tags": ["Mer"], "tags_ids": [2], "photo": { "name": "a" },
        });
        let read = |text: &str| {
            let form = FormState::filled(pairs(text.as_bytes()).unwrap_or_default());
            chosen_values(&resource, &form)
        };
        let values = read("id=4&etat=&visible=true&nom=Autre").unwrap_or_default();
        assert_eq!(values, [("visible", json!(true))]);
        // Le nom du lien et le fichier ne se renvoient pas. Les secondes restent.
        let expected = json!({
            "nom": "Phare", "etat": "neuf", "visible": true,
            "vu_le": "2026-07-14T07:30:12Z", "tags_ids": [2],
        });
        assert_eq!(replaced(&resource, &item, &values), Some(expected));
        let same = [("etat", json!("neuf"))];
        assert_eq!(replaced(&resource, &item, &same), None);
        assert!(read("etat=inconnu").is_err() && read("visible=on").is_err());
        assert!(read("etat=&visible=").is_ok_and(|values| values.is_empty()));
    }
}
