//! URL d'un fichier joint, dans l'API et dans les pages.

use axum::Json;
use axum::extract::{OriginalUri, State};
use axum::http::StatusCode;

use super::received::{Content, FileName, Sent};
use super::{File, FileInfo, FileStore};
use crate::access::{Access, Routes};
use crate::input::{Path, Query};
use crate::journal::note_file;
use crate::page::done;
use crate::{Error, ErrorKind, Result};

/// Trouve les fichiers dans l'état des routes, en général un service.
type Store<S> = fn(&S) -> &dyn FileStore;

/// Fin de l'adresse qui retire un fichier depuis une page.
const REMOVAL: &str = "/suppression";

impl<S: Clone + Send + Sync + 'static> Routes<S> {
    /// Ajoute la lecture, l'envoi et le retrait d'un fichier. `path` contient `{id}`.
    pub fn file(self, path: &str, read: Access, write: Access, store: Store<S>) -> Self {
        self.get(
            path,
            read,
            async move |State(state): State<S>, Path(id): Path<i64>| {
                let file = store(&state).read(id).await?;
                file.ok_or_else(missing)
            },
        )
        .summary("Lire le fichier")
        .returns_file()
        .put(
            path,
            write,
            async move |State(state): State<S>,
                        Path(id): Path<i64>,
                        OriginalUri(uri): OriginalUri,
                        Query(FileName { name }): Query<FileName>,
                        Content(content): Content| {
                let file = File::new(&name, content)?;
                let info = file.info.clone();
                save(store(&state), id, file).await?;
                note_file(field(uri.path()));
                Ok::<_, Error>(Json(info))
            },
        )
        .summary("Envoyer le fichier")
        .description("Le corps de la demande est le contenu, sans formulaire. Il remplace le fichier précédent.")
        .parameters::<FileName>()
        .accepts_file()
        .returns::<FileInfo>(StatusCode::OK)
        .delete(
            path,
            write,
            async move |State(state): State<S>,
                        Path(id): Path<i64>,
                        OriginalUri(uri): OriginalUri| {
                remove(store(&state), id).await?;
                note_file(field(uri.path()));
                Ok::<_, Error>(StatusCode::NO_CONTENT)
            },
        )
        .summary("Retirer le fichier")
        .answers(StatusCode::NO_CONTENT)
    }

    /// Ajoute les formulaires qui envoient et retirent un fichier.
    ///
    /// La personne revient à `path`, qui montre le fichier.
    pub fn file_form(self, path: &str, write: Access, store: Store<S>) -> Self {
        self.action(
            path,
            write,
            async move |State(state): State<S>,
                        Path(id): Path<i64>,
                        OriginalUri(uri): OriginalUri,
                        Sent(file): Sent| {
                save(store(&state), id, file).await?;
                note_file(field(uri.path()));
                done(uri.path(), "modifie")
            },
        )
        .action(
            &format!("{path}{REMOVAL}"),
            write,
            async move |State(state): State<S>,
                        Path(id): Path<i64>,
                        OriginalUri(uri): OriginalUri| {
                remove(store(&state), id).await?;
                let page = uri.path().trim_end_matches(REMOVAL);
                note_file(field(page));
                done(page, "modifie")
            },
        )
    }
}

/// Nom du champ, à la fin de l'adresse.
fn field(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or_default()
}

async fn save(store: &dyn FileStore, id: i64, file: File) -> Result<()> {
    let is_saved = store.write(id, file).await?;
    is_saved
        .then_some(())
        .ok_or_else(|| Error::new(ErrorKind::NotFound, "cet élément n'existe pas"))
}

async fn remove(store: &dyn FileStore, id: i64) -> Result<()> {
    store.remove(id).await?.then_some(()).ok_or_else(missing)
}

fn missing() -> Error {
    Error::new(ErrorKind::NotFound, "aucun fichier")
}
