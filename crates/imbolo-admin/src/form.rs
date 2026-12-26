//! Ajout, modification et lecture d'un élément.

use askama::Template;
use axum::extract::{RawForm, State};
use axum::http::Method;
use axum::response::{IntoResponse, Response};
use imbolo_runtime::access::Routes;
use imbolo_runtime::input::{FormState, Path};
use imbolo_runtime::page::{Frame, Page, Sent, Visit, again, done};
use imbolo_runtime::time::Zone;
use imbolo_runtime::{Error, ErrorKind, Result};
use serde_json::Value;

use crate::file::Attached;
use crate::input::{Input, Shape};
use crate::journal::Action;
use crate::resource::{Field, Kind, Resource};
use crate::shell::Shell;
use crate::value::{self, Cell, Reader};
use crate::{Here, OPEN, journal};

/// Suite choisie après l'enregistrement.
const NEXT: &str = "_suite";
/// Empreinte de l'élément à l'ouverture du formulaire.
const FINGERPRINT: &str = "_empreinte";

#[derive(Template)]
#[template(path = "formulaire.html")]
struct FormPage {
    shell: Shell,
    resource: &'static Resource,
    title: String,
    /// Adresse de l'élément, vide pour un ajout.
    item: String,
    form: FormState,
    sections: Vec<(&'static str, Vec<Input>)>,
    files: Vec<Attached>,
    fingerprint: String,
    can_delete: bool,
    can_follow: bool,
}

#[derive(Template)]
#[template(path = "fiche.html")]
struct SheetPage {
    shell: Shell,
    resource: &'static Resource,
    title: String,
    item: String,
    lines: Vec<(&'static Field, Cell)>,
    files: Vec<Attached>,
    can_delete: bool,
    can_follow: bool,
    /// Champ qui empêche la modification, vide si c'est une question de droit.
    obstacle: &'static str,
}

pub(crate) fn routes(page: &str) -> Routes<Here> {
    let (add, item) = (format!("{page}/ajouter"), format!("{page}/{{id}}"));
    Routes::new()
        .page(&add, OPEN, create_page)
        .action(&add, OPEN, create)
        .page(&item, OPEN, item_page)
        .action(&item, OPEN, update)
}

impl Here {
    /// Lit l'élément. L'identifiant est un nombre : il ne peut pas changer l'adresse.
    pub(crate) async fn item(&self, visit: &Visit, id: i64) -> Result<Value> {
        let path = format!("{}/{id}", self.resource.api);
        Ok(self.admin.0.site.read(visit, &path).await?.content)
    }

    /// Une page d'écriture n'est pas proposée à qui ne peut pas écrire. L'API garde le dernier mot.
    fn writable(&self, is_allowed: bool) -> Result<()> {
        if !is_allowed {
            return Err(Error::new(ErrorKind::Forbidden, "droit insuffisant"));
        }
        match self.resource.unknown() {
            Some(_) => Err(Error::new(
                ErrorKind::Forbidden,
                "cette ressource se modifie seulement par son API",
            )),
            None => Ok(()),
        }
    }

    async fn sections(
        &self,
        form: &FormState,
        visit: &Visit,
        frame: &Frame,
    ) -> Result<Vec<(&'static str, Vec<Input>)>> {
        let mut sections = Vec::new();
        for (title, fields) in self.admin.0.settings.sections(self.resource) {
            let mut inputs = Vec::new();
            for field in fields {
                let input = Input::read(&self.admin, self.resource, field, form, visit, frame);
                inputs.push(input.await?);
            }
            sections.push((title, inputs));
        }
        Ok(sections)
    }

    async fn form_page(
        &self,
        visit: &Visit,
        shell: Shell,
        form: FormState,
        saved: Option<(i64, &Value)>,
    ) -> Result<FormPage> {
        let resource = self.resource;
        let sections = self.sections(&form, visit, &shell.frame).await?;
        let item = saved.map(|(id, _)| format!("{}/{id}", resource.page));
        let files = saved.map(|(id, item)| Attached::all(resource, id, item));
        Ok(FormPage {
            title: saved.map_or_else(
                || shell.with("Ajouter dans {}", shell.frame.t(resource.title)),
                |(_, item)| value::title(resource, item),
            ),
            item: item.unwrap_or_default(),
            files: files.unwrap_or_default(),
            fingerprint: saved
                .map_or_else(String::new, |(_, item)| value::fingerprint(resource, item)),
            can_delete: shell.frame.allows(resource.access.delete),
            can_follow: journal::is_readable(resource, &shell.frame),
            shell,
            resource,
            form,
            sections,
        })
    }
}

async fn create_page(State(here): State<Here>, visit: Visit, shell: Shell) -> Result<Response> {
    here.writable(shell.frame.allows(here.resource.access.create))?;
    let fields = here.resource.inputs();
    let form = FormState::filled(fields.map(|field| (field.name, field.initial)));
    let page = here.form_page(&visit, shell, form, None).await?;
    Ok(Page(page).into_response())
}

async fn item_page(
    State(here): State<Here>,
    Path(id): Path<i64>,
    visit: Visit,
    shell: Shell,
) -> Result<Response> {
    let resource = here.resource;
    let item = here.item(&visit, id).await?;
    let can_update = shell.frame.allows(resource.access.update);
    if can_update && resource.unknown().is_none() {
        let form = value::form(resource, &item, &shell.frame.zone);
        let page = here.form_page(&visit, shell, form, Some((id, &item)));
        return Ok(Page(page.await?).into_response());
    }
    let fields = resource.inputs();
    let reader = here.admin.0.settings.reader(resource, &shell.frame);
    let lines = fields.map(|field| (field, reader.cell(field, &item)));
    let page = SheetPage {
        title: value::title(resource, &item),
        item: format!("{}/{id}", resource.page),
        lines: lines.collect(),
        files: Attached::all(resource, id, &item),
        can_delete: shell.frame.allows(resource.access.delete),
        can_follow: journal::is_readable(resource, &shell.frame),
        obstacle: resource
            .unknown()
            .filter(|_| can_update)
            .map_or("", |field| field.label),
        shell,
        resource,
    };
    Ok(Page(page).into_response())
}

/// Champs destinés à l'API, séparés de ceux de la page.
struct Received {
    fields: Vec<(String, String)>,
    next: String,
    fingerprint: String,
}

impl Received {
    fn read(body: &[u8]) -> Result<Self> {
        let pairs: Vec<(String, String)> = serde_urlencoded::from_bytes(body)
            .map_err(|_| Error::new(ErrorKind::Invalid, "formulaire incorrect"))?;
        let mut received = Self {
            fields: Vec::new(),
            next: String::new(),
            fingerprint: String::new(),
        };
        for (name, value) in pairs {
            match name.as_str() {
                NEXT => received.next = value,
                FINGERPRINT => received.fingerprint = value,
                // Un navigateur envoie toujours les fins de ligne de HTTP.
                _ => received.fields.push((name, value.replace("\r\n", "\n"))),
            }
        }
        Ok(received)
    }

    fn state(&self) -> FormState {
        FormState::filled(self.fields.iter().cloned())
    }

    fn body(&self) -> Result<Sent> {
        let text = serde_urlencoded::to_string(&self.fields);
        let text = text.map_err(|_| Error::new(ErrorKind::Invalid, "formulaire incorrect"))?;
        Ok(Sent::Form(text))
    }

    /// Page ouverte après l'enregistrement.
    fn next(&self, resource: &Resource, id: &Value, notice: &str) -> Result<Response> {
        let page = resource.page;
        // Un fichier se joint à un élément enregistré : sa page s'ouvre après l'ajout.
        let has_files = notice == "cree" && resource.files().next().is_some();
        let path = match self.next.as_str() {
            "autre" => format!("{page}/ajouter"),
            "rester" => format!("{page}/{id}"),
            _ if has_files => format!("{page}/{id}"),
            _ => page.to_owned(),
        };
        Ok(done(&path, notice)?.into_response())
    }
}

async fn create(
    State(here): State<Here>,
    visit: Visit,
    shell: Shell,
    RawForm(body): RawForm,
) -> Result<Response> {
    here.writable(shell.frame.allows(here.resource.access.create))?;
    let received = Received::read(&body)?;
    let site = &here.admin.0.site;
    let sent = site.send(&visit, Method::POST, here.resource.api, received.body()?);
    match sent.await {
        Ok(answer) => {
            let item = &answer.content;
            let title = value::title(here.resource, item);
            here.note(&visit, Action::Addition, &item["id"], &title, &[])
                .await;
            received.next(here.resource, &item["id"], "cree")
        }
        Err(error) => here.refuse(&visit, shell, &received, error, None).await,
    }
}

async fn update(
    State(here): State<Here>,
    Path(id): Path<i64>,
    visit: Visit,
    shell: Shell,
    RawForm(body): RawForm,
) -> Result<Response> {
    let resource = here.resource;
    here.writable(shell.frame.allows(resource.access.update))?;
    let received = Received::read(&body)?;
    let item = here.item(&visit, id).await?;
    let saved = Some((id, &item));
    if received.fingerprint != value::fingerprint(resource, &item) {
        let error = changed(
            resource,
            &item,
            &received.state(),
            &here.admin.0.settings.reader(resource, &shell.frame),
        );
        return here.refuse(&visit, shell, &received, error, saved).await;
    }
    let path = format!("{}/{id}", resource.api);
    let sent = here
        .admin
        .0
        .site
        .send(&visit, Method::PUT, &path, received.body()?);
    match sent.await {
        Ok(_) => {
            let zone = &shell.frame.zone;
            let state = received.state();
            let changed = different(resource, &item, &state, zone);
            let fields: Vec<_> = changed.map(|field| field.name).collect();
            // Enregistrer sans rien changer n'apprend rien à personne.
            if !fields.is_empty() {
                let title = value::title(resource, &item);
                here.note(&visit, Action::Change, id, &title, &fields).await;
            }
            received.next(resource, &id.into(), "modifie")
        }
        Err(error) => here.refuse(&visit, shell, &received, error, saved).await,
    }
}

impl Here {
    /// Page de l'élément avec la raison d'un fichier refusé.
    pub(crate) async fn refuse_file(
        &self,
        visit: &Visit,
        shell: Shell,
        id: i64,
        error: Error,
    ) -> Result<Response> {
        let is_clear = matches!(error.kind, ErrorKind::Invalid | ErrorKind::TooLarge);
        if !is_clear || !shell.frame.allows(self.resource.access.update) {
            return Err(error);
        }
        let status = error.kind.status();
        let item = self.item(visit, id).await?;
        let form = value::form(self.resource, &item, &shell.frame.zone).refused(error);
        let page = self.form_page(visit, shell, form, Some((id, &item)));
        Ok((status, Page(page.await?)).into_response())
    }

    /// Réaffiche la saisie. La page des choix n'est lue que si la personne peut corriger.
    async fn refuse(
        &self,
        visit: &Visit,
        shell: Shell,
        received: &Received,
        error: Error,
        saved: Option<(i64, &Value)>,
    ) -> Result<Response> {
        let form = received.state().refused(error.clone());
        let page = self.form_page(visit, shell, form.clone(), saved).await?;
        again(form, error, |_| page)
    }
}

/// Champs dont la saisie diffère de la valeur enregistrée.
fn different<'a>(
    resource: &'a Resource,
    item: &'a Value,
    form: &'a FormState,
    zone: &'a Zone,
) -> impl Iterator<Item = &'static Field> + 'a {
    resource.inputs().filter(move |field| {
        let saved = value::input(field, item, zone);
        let typed = form.value(field.name);
        match field.kind {
            Kind::Boolean => (saved == "true") != form.is_checked(field.name),
            Kind::Links(_) => {
                let mut chosen = form.ids(field.name);
                chosen.sort_unstable();
                chosen != value::links(&item[field.name])
            }
            _ => saved != typed,
        }
    })
}

/// Quelqu'un a modifié l'élément depuis l'ouverture du formulaire : montrer chaque différence.
fn changed(resource: &Resource, item: &Value, form: &FormState, reader: &Reader<'_>) -> Error {
    let different = different(resource, item, form, &reader.frame.zone);
    let fields = different.map(|field| {
        let text = match reader.cell(field, item) {
            Cell::Text(text) | Cell::Alert(text) | Cell::Link(_, text) | Cell::Color(text) => text,
            Cell::Empty => reader.frame.t("Non renseigné"),
        };
        (
            field.name,
            format!("Valeur enregistrée entre-temps : {text}"),
        )
    });
    let mut error = Error::invalid_fields(fields);
    error.kind = ErrorKind::Conflict;
    "Cet élément a changé depuis l'ouverture de cette page. Vérifiez les valeurs, puis enregistrez de nouveau."
        .clone_into(&mut error.message);
    error
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separe_les_champs_de_la_page() {
        let received = Received::read(b"nom=a%0D%0Ab&_suite=autre&_empreinte=12&tags=1&tags=2");
        let received = received.unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(
            (received.next.as_str(), received.fingerprint.as_str()),
            ("autre", "12")
        );
        assert_eq!(
            received.body().ok(),
            Some(Sent::Form("nom=a%0Ab&tags=1&tags=2".to_owned()))
        );
    }
}
