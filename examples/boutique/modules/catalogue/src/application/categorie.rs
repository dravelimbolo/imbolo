//! Cas d'usage de Categorie.

use std::sync::Arc;

use async_trait::async_trait;
use imbolo_runtime::journal::{Deed, differences, note};
use imbolo_runtime::{Error, ErrorKind, Result};

use crate::domain::categorie::{Categorie, CategorieContent, CategorieSearch};

/// Nom de la ressource dans le journal.
const RESOURCE: &str = "catalogue.categories";
/// Nombre maximal d'éléments rendus en une fois.
pub const MAXIMUM_PAGE_SIZE: u64 = 100;

/// Stockage attendu par le service.
#[async_trait]
pub trait CategorieRepository: Send + Sync {
    async fn list(
        &self,
        search: &CategorieSearch,
        page: u64,
        size: u64,
    ) -> imbolo_runtime::Result<Vec<Categorie>>;
    /// Nombre d'éléments qui répondent aux critères.
    async fn count(&self, search: &CategorieSearch) -> imbolo_runtime::Result<u64>;
    async fn find(&self, id: i64) -> imbolo_runtime::Result<Option<Categorie>>;
    async fn insert(&self, content: CategorieContent) -> imbolo_runtime::Result<Categorie>;
    /// Rend `None` si l'élément n'existe pas.
    async fn update(
        &self,
        id: i64,
        content: CategorieContent,
    ) -> imbolo_runtime::Result<Option<Categorie>>;
    /// Rend `false` si l'élément n'existe pas.
    async fn delete(&self, id: i64) -> imbolo_runtime::Result<bool>;
}

/// Construit le service sur son stockage.
pub fn service(repository: Arc<dyn CategorieRepository>) -> Arc<CategorieService> {
    Arc::new(CategorieService::new(repository))
}

/// Service de Categorie.
pub struct CategorieService {
    repository: Arc<dyn CategorieRepository>,
}

impl CategorieService {
    pub fn new(repository: Arc<dyn CategorieRepository>) -> Self {
        Self { repository }
    }

    /// Rend une page des éléments qui répondent aux critères. La première porte le numéro 0.
    pub async fn list(
        &self,
        search: &CategorieSearch,
        page: u64,
        size: u64,
    ) -> Result<Vec<Categorie>> {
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
    pub async fn count(&self, search: &CategorieSearch) -> Result<u64> {
        self.repository.count(search).await
    }

    pub async fn find(&self, id: i64) -> Result<Categorie> {
        self.repository.find(id).await?.ok_or_else(|| missing(id))
    }

    pub async fn create(&self, content: CategorieContent) -> Result<Categorie> {
        check(&content)?;
        let item = self.repository.insert(content).await?;
        note(Deed::added(RESOURCE, item.id, &item.content.nom));
        Ok(item)
    }

    pub async fn update(&self, id: i64, content: CategorieContent) -> Result<Categorie> {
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

fn check(content: &CategorieContent) -> Result<()> {
    let errors = content.errors();
    if errors.is_empty() {
        return Ok(());
    }
    Err(Error::invalid_fields(errors))
}

/// Champs changés, pour le journal. Il garde leur nom, jamais leur valeur.
fn changes(before: &CategorieContent, after: &CategorieContent) -> Vec<&'static str> {
    differences([("nom", before.nom != after.nom)])
}

fn missing(id: i64) -> Error {
    Error::new(ErrorKind::NotFound, format!("categorie {id} introuvable"))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    use async_trait::async_trait;

    use super::*;

    /// Stockage simulé, sans base de données.
    #[derive(Default)]
    struct MockCategorieRepository {
        rows: Mutex<BTreeMap<i64, CategorieContent>>,
        requested_size: Mutex<u64>,
    }

    #[async_trait]
    impl CategorieRepository for MockCategorieRepository {
        async fn list(
            &self,
            _search: &CategorieSearch,
            _page: u64,
            size: u64,
        ) -> Result<Vec<Categorie>> {
            *self.requested_size.lock().unwrap() = size;
            Ok(Vec::new())
        }

        async fn count(&self, _search: &CategorieSearch) -> Result<u64> {
            Ok(self.rows.lock().unwrap().len() as u64)
        }

        async fn find(&self, id: i64) -> Result<Option<Categorie>> {
            let content = self.rows.lock().unwrap().get(&id).cloned();
            Ok(content.map(|content| Categorie { id, content }))
        }

        async fn insert(&self, content: CategorieContent) -> Result<Categorie> {
            let mut rows = self.rows.lock().unwrap();
            let id = rows.keys().last().map_or(1, |last| last + 1);
            rows.insert(id, content.clone());
            Ok(Categorie { id, content })
        }

        async fn update(&self, id: i64, content: CategorieContent) -> Result<Option<Categorie>> {
            let mut rows = self.rows.lock().unwrap();
            Ok(rows.get_mut(&id).map(|row| {
                row.clone_from(&content);
                Categorie { id, content }
            }))
        }

        async fn delete(&self, id: i64) -> Result<bool> {
            Ok(self.rows.lock().unwrap().remove(&id).is_some())
        }
    }

    fn content() -> CategorieContent {
        CategorieContent {
            nom: "Exemple".to_owned(),
        }
    }

    #[tokio::test]
    async fn cree_modifie_puis_supprime() {
        let service = CategorieService::new(Arc::new(MockCategorieRepository::default()));
        let created = service.create(content()).await.unwrap();
        assert_eq!(service.find(created.id).await, Ok(created.clone()));
        assert_eq!(service.count(&CategorieSearch::default()).await, Ok(1));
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
        let repository = Arc::new(MockCategorieRepository::default());
        let service = CategorieService::new(repository.clone());
        let search = CategorieSearch::default();
        service.list(&search, 0, u64::MAX).await.unwrap();
        assert_eq!(
            *repository.requested_size.lock().unwrap(),
            MAXIMUM_PAGE_SIZE
        );
        assert_eq!(service.list(&search, u64::MAX, 2).await, Ok(Vec::new()));
    }

    #[tokio::test]
    async fn refuse_un_contenu_invalide() {
        let service = CategorieService::new(Arc::new(MockCategorieRepository::default()));
        for text in [" ".to_owned(), "x".repeat(61)] {
            let mut content = content();
            content.nom = text;
            let error = service.create(content).await.unwrap_err();
            assert_eq!(error.kind, ErrorKind::Invalid);
            assert!(error.fields.contains_key("nom"));
        }
    }
}
