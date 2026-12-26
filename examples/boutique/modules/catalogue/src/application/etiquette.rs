//! Cas d'usage de Etiquette.

use std::sync::Arc;

use async_trait::async_trait;
use imbolo_runtime::journal::{Deed, differences, note};
use imbolo_runtime::{Error, ErrorKind, Result};

use crate::domain::etiquette::{Etiquette, EtiquetteContent, EtiquetteSearch};

/// Nom de la ressource dans le journal.
const RESOURCE: &str = "catalogue.etiquettes";
/// Nombre maximal d'éléments rendus en une fois.
pub const MAXIMUM_PAGE_SIZE: u64 = 100;

/// Stockage attendu par le service.
#[async_trait]
pub trait EtiquetteRepository: Send + Sync {
    async fn list(
        &self,
        search: &EtiquetteSearch,
        page: u64,
        size: u64,
    ) -> imbolo_runtime::Result<Vec<Etiquette>>;
    /// Nombre d'éléments qui répondent aux critères.
    async fn count(&self, search: &EtiquetteSearch) -> imbolo_runtime::Result<u64>;
    async fn find(&self, id: i64) -> imbolo_runtime::Result<Option<Etiquette>>;
    async fn insert(&self, content: EtiquetteContent) -> imbolo_runtime::Result<Etiquette>;
    /// Rend `None` si l'élément n'existe pas.
    async fn update(
        &self,
        id: i64,
        content: EtiquetteContent,
    ) -> imbolo_runtime::Result<Option<Etiquette>>;
    /// Rend `false` si l'élément n'existe pas.
    async fn delete(&self, id: i64) -> imbolo_runtime::Result<bool>;
}

/// Construit le service sur son stockage.
pub fn service(repository: Arc<dyn EtiquetteRepository>) -> Arc<EtiquetteService> {
    Arc::new(EtiquetteService::new(repository))
}

/// Service de Etiquette.
pub struct EtiquetteService {
    repository: Arc<dyn EtiquetteRepository>,
}

impl EtiquetteService {
    pub fn new(repository: Arc<dyn EtiquetteRepository>) -> Self {
        Self { repository }
    }

    /// Rend une page des éléments qui répondent aux critères. La première porte le numéro 0.
    pub async fn list(
        &self,
        search: &EtiquetteSearch,
        page: u64,
        size: u64,
    ) -> Result<Vec<Etiquette>> {
        let size = size.clamp(1, MAXIMUM_PAGE_SIZE);
        // La base compte en entiers signés : au-delà, la page est vide.
        if page
            .checked_mul(size)
            .is_none_or(|offset| i64::try_from(offset).is_err())
        {
            return Ok(Vec::new());
        }
        self.repository.list(search, page, size).await
    }

    /// Rend le nombre total d'éléments qui répondent aux critères.
    pub async fn count(&self, search: &EtiquetteSearch) -> Result<u64> {
        self.repository.count(search).await
    }

    pub async fn find(&self, id: i64) -> Result<Etiquette> {
        self.repository.find(id).await?.ok_or_else(|| missing(id))
    }

    pub async fn create(&self, content: EtiquetteContent) -> Result<Etiquette> {
        check(&content)?;
        let item = self.repository.insert(content).await?;
        note(Deed::added(RESOURCE, item.id, &item.content.nom));
        Ok(item)
    }

    pub async fn update(&self, id: i64, content: EtiquetteContent) -> Result<Etiquette> {
        check(&content)?;
        let before = self.find(id).await?.content;
        let updated = self.repository.update(id, content).await?;
        let item = updated.ok_or_else(|| missing(id))?;
        let fields = changes(&before, &item.content);
        note(Deed::changed(RESOURCE, id, &item.content.nom, &fields));
        Ok(item)
    }

    pub async fn delete(&self, id: i64) -> Result<()> {
        let item = self.find(id).await?;
        if !self.repository.delete(id).await? {
            return Err(missing(id));
        }
        note(Deed::removed(RESOURCE, item.id, &item.content.nom));
        Ok(())
    }
}

fn check(content: &EtiquetteContent) -> Result<()> {
    let errors = content.errors();
    if errors.is_empty() {
        return Ok(());
    }
    Err(Error::invalid_fields(errors))
}

/// Champs changés, pour le journal. Il garde leur nom, jamais leur valeur.
fn changes(before: &EtiquetteContent, after: &EtiquetteContent) -> Vec<&'static str> {
    differences([("nom", before.nom != after.nom)])
}

fn missing(id: i64) -> Error {
    Error::new(ErrorKind::NotFound, format!("etiquette {id} introuvable"))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    use async_trait::async_trait;

    use super::*;

    /// Stockage simulé, sans base de données.
    #[derive(Default)]
    struct MockEtiquetteRepository {
        rows: Mutex<BTreeMap<i64, EtiquetteContent>>,
        requested_size: Mutex<u64>,
    }

    #[async_trait]
    impl EtiquetteRepository for MockEtiquetteRepository {
        async fn list(
            &self,
            _search: &EtiquetteSearch,
            _page: u64,
            size: u64,
        ) -> Result<Vec<Etiquette>> {
            *self.requested_size.lock().unwrap() = size;
            Ok(Vec::new())
        }

        async fn count(&self, _search: &EtiquetteSearch) -> Result<u64> {
            Ok(self.rows.lock().unwrap().len() as u64)
        }

        async fn find(&self, id: i64) -> Result<Option<Etiquette>> {
            let content = self.rows.lock().unwrap().get(&id).cloned();
            Ok(content.map(|content| Etiquette { id, content }))
        }

        async fn insert(&self, content: EtiquetteContent) -> Result<Etiquette> {
            let mut rows = self.rows.lock().unwrap();
            let id = rows.keys().last().map_or(1, |last| last + 1);
            rows.insert(id, content.clone());
            Ok(Etiquette { id, content })
        }

        async fn update(&self, id: i64, content: EtiquetteContent) -> Result<Option<Etiquette>> {
            let mut rows = self.rows.lock().unwrap();
            Ok(rows.get_mut(&id).map(|row| {
                row.clone_from(&content);
                Etiquette { id, content }
            }))
        }

        async fn delete(&self, id: i64) -> Result<bool> {
            Ok(self.rows.lock().unwrap().remove(&id).is_some())
        }
    }

    fn content() -> EtiquetteContent {
        EtiquetteContent {
            nom: "Exemple".to_owned(),
        }
    }

    #[tokio::test]
    async fn cree_modifie_puis_supprime() {
        let service = EtiquetteService::new(Arc::new(MockEtiquetteRepository::default()));
        let created = service.create(content()).await.unwrap();
        assert_eq!(service.find(created.id).await, Ok(created.clone()));
        assert_eq!(service.count(&EtiquetteSearch::default()).await, Ok(1));
        assert_eq!(
            service.update(created.id, content()).await,
            Ok(created.clone())
        );
        assert_eq!(service.delete(created.id).await, Ok(()));
        let absent = Err(ErrorKind::NotFound);
        assert_eq!(service.find(created.id).await.map_err(|e| e.kind), absent);
        assert_eq!(
            service
                .update(created.id, content())
                .await
                .map_err(|e| e.kind),
            absent
        );
        assert_eq!(
            service.delete(created.id).await.unwrap_err().kind,
            ErrorKind::NotFound
        );
    }

    #[tokio::test]
    async fn limite_la_taille_des_pages() {
        let repository = Arc::new(MockEtiquetteRepository::default());
        let service = EtiquetteService::new(repository.clone());
        let search = EtiquetteSearch::default();
        service.list(&search, 0, u64::MAX).await.unwrap();
        assert_eq!(
            *repository.requested_size.lock().unwrap(),
            MAXIMUM_PAGE_SIZE
        );
        assert_eq!(service.list(&search, u64::MAX, 2).await, Ok(Vec::new()));
    }

    #[tokio::test]
    async fn refuse_un_contenu_invalide() {
        let service = EtiquetteService::new(Arc::new(MockEtiquetteRepository::default()));
        for text in [" ".to_owned(), "x".repeat(41)] {
            let mut content = content();
            content.nom = text;
            let error = service.create(content).await.unwrap_err();
            assert_eq!(error.kind, ErrorKind::Invalid);
            assert!(error.fields.contains_key("nom"));
        }
    }
}
