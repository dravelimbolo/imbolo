//! Cas d'usage de Produit.

use std::sync::Arc;

use async_trait::async_trait;
use imbolo_runtime::journal::{Deed, differences, note};
use imbolo_runtime::{Error, ErrorKind, Result};

use crate::domain::produit::{Produit, ProduitContent, ProduitSearch};

/// Nom de la ressource dans le journal.
const RESOURCE: &str = "catalogue.produits";
/// Nombre maximal d'éléments rendus en une fois.
pub const MAXIMUM_PAGE_SIZE: u64 = 100;

/// Stockage attendu par le service.
#[async_trait]
pub trait ProduitRepository: Send + Sync {
    async fn list(
        &self,
        search: &ProduitSearch,
        page: u64,
        size: u64,
    ) -> imbolo_runtime::Result<Vec<Produit>>;
    /// Nombre d'éléments qui répondent aux critères.
    async fn count(&self, search: &ProduitSearch) -> imbolo_runtime::Result<u64>;
    async fn find(&self, id: i64) -> imbolo_runtime::Result<Option<Produit>>;
    async fn insert(&self, content: ProduitContent) -> imbolo_runtime::Result<Produit>;
    /// Rend `None` si l'élément n'existe pas.
    async fn update(
        &self,
        id: i64,
        content: ProduitContent,
    ) -> imbolo_runtime::Result<Option<Produit>>;
    /// Rend `false` si l'élément n'existe pas.
    async fn delete(&self, id: i64) -> imbolo_runtime::Result<bool>;
    /// Noms des éléments liés. Un élément absent n'a pas de nom.
    async fn links(
        &self,
        content: &ProduitContent,
    ) -> imbolo_runtime::Result<crate::domain::produit::ProduitLinks>;
    /// Éléments à proposer pour `categorie_id`, avec l'élément `current`.
    async fn categorie_choices(
        &self,
        current: Option<i64>,
    ) -> imbolo_runtime::Result<Vec<imbolo_runtime::input::Choice>>;
    /// Éléments à proposer pour `etiquettes_ids`, avec l'élément `current`.
    async fn etiquettes_choices(
        &self,
        current: Vec<i64>,
    ) -> imbolo_runtime::Result<Vec<imbolo_runtime::input::Choice>>;
    /// Fichiers `photo` de chaque élément.
    fn photo(&self) -> &dyn imbolo_runtime::file::FileStore;
}

/// Construit le service sur son stockage.
pub fn service(repository: Arc<dyn ProduitRepository>) -> Arc<ProduitService> {
    Arc::new(ProduitService::new(repository))
}

/// Service de Produit.
pub struct ProduitService {
    repository: Arc<dyn ProduitRepository>,
}

impl ProduitService {
    pub fn new(repository: Arc<dyn ProduitRepository>) -> Self {
        Self { repository }
    }

    /// Rend une page des éléments qui répondent aux critères. La première porte le numéro 0.
    pub async fn list(&self, search: &ProduitSearch, page: u64, size: u64) -> Result<Vec<Produit>> {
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
    pub async fn count(&self, search: &ProduitSearch) -> Result<u64> {
        self.repository.count(search).await
    }

    pub async fn find(&self, id: i64) -> Result<Produit> {
        self.repository.find(id).await?.ok_or_else(|| missing(id))
    }

    pub async fn create(&self, content: ProduitContent) -> Result<Produit> {
        check(&content)?;
        self.check_links(&content).await?;
        let item = self.repository.insert(content).await?;
        note(Deed::added(RESOURCE, item.id, &item.content.nom));
        Ok(item)
    }

    pub async fn update(&self, id: i64, content: ProduitContent) -> Result<Produit> {
        check(&content)?;
        self.check_links(&content).await?;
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

    /// Refuse un lien vers un élément absent.
    async fn check_links(&self, content: &ProduitContent) -> Result<()> {
        let links = self.repository.links(content).await?;
        let mut errors = Vec::new();
        if links.categorie.is_none() {
            errors.push(("categorie_id", "cet élément n'existe pas".to_owned()));
        }
        if links.etiquettes.len()
            < content
                .etiquettes_ids
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
        {
            errors.push(("etiquettes_ids", "cet élément n'existe pas".to_owned()));
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(Error::invalid_fields(errors))
        }
    }

    /// Éléments à proposer pour `categorie_id`, avec l'élément `current`.
    pub async fn categorie_choices(
        &self,
        current: Option<i64>,
    ) -> Result<Vec<imbolo_runtime::input::Choice>> {
        self.repository.categorie_choices(current).await
    }

    /// Éléments à proposer pour `etiquettes_ids`, avec l'élément `current`.
    pub async fn etiquettes_choices(
        &self,
        current: Vec<i64>,
    ) -> Result<Vec<imbolo_runtime::input::Choice>> {
        self.repository.etiquettes_choices(current).await
    }

    /// Fichiers `photo` de chaque élément. Ajouter ici les règles du projet.
    pub fn photo(&self) -> &dyn imbolo_runtime::file::FileStore {
        self.repository.photo()
    }
}

fn check(content: &ProduitContent) -> Result<()> {
    let errors = content.errors();
    if errors.is_empty() {
        return Ok(());
    }
    Err(Error::invalid_fields(errors))
}

/// Champs changés, pour le journal. Il garde leur nom, jamais leur valeur.
fn changes(before: &ProduitContent, after: &ProduitContent) -> Vec<&'static str> {
    differences([
        ("nom", before.nom != after.nom),
        ("reference", before.reference != after.reference),
        ("description", before.description != after.description),
        ("prix", before.prix != after.prix),
        ("stock", before.stock != after.stock),
        ("etat", before.etat != after.etat),
        ("matiere", before.matiere != after.matiere),
        ("couleur", before.couleur != after.couleur),
        ("parution", before.parution != after.parution),
        ("fabricant", before.fabricant != after.fabricant),
        ("categorie_id", before.categorie_id != after.categorie_id),
        (
            "etiquettes_ids",
            before
                .etiquettes_ids
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                != after
                    .etiquettes_ids
                    .iter()
                    .collect::<std::collections::BTreeSet<_>>(),
        ),
    ])
}

fn missing(id: i64) -> Error {
    Error::new(ErrorKind::NotFound, format!("produit {id} introuvable"))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    use async_trait::async_trait;

    use super::*;

    /// Stockage simulé, sans base de données.
    #[derive(Default)]
    struct MockProduitRepository {
        rows: Mutex<BTreeMap<i64, ProduitContent>>,
        requested_size: Mutex<u64>,
    }

    #[async_trait]
    impl ProduitRepository for MockProduitRepository {
        async fn list(
            &self,
            _search: &ProduitSearch,
            _page: u64,
            size: u64,
        ) -> Result<Vec<Produit>> {
            *self.requested_size.lock().unwrap() = size;
            Ok(Vec::new())
        }

        async fn count(&self, _search: &ProduitSearch) -> Result<u64> {
            Ok(self.rows.lock().unwrap().len() as u64)
        }

        async fn find(&self, id: i64) -> Result<Option<Produit>> {
            let content = self.rows.lock().unwrap().get(&id).cloned();
            Ok(content.map(|content| Produit {
                id,
                content,
                links: Default::default(),
                photo: None,
            }))
        }

        async fn insert(&self, content: ProduitContent) -> Result<Produit> {
            let mut rows = self.rows.lock().unwrap();
            let id = rows.keys().last().map_or(1, |last| last + 1);
            rows.insert(id, content.clone());
            Ok(Produit {
                id,
                content,
                links: Default::default(),
                photo: None,
            })
        }

        async fn update(&self, id: i64, content: ProduitContent) -> Result<Option<Produit>> {
            let mut rows = self.rows.lock().unwrap();
            Ok(rows.get_mut(&id).map(|row| {
                row.clone_from(&content);
                Produit {
                    id,
                    content,
                    links: Default::default(),
                    photo: None,
                }
            }))
        }

        async fn delete(&self, id: i64) -> Result<bool> {
            Ok(self.rows.lock().unwrap().remove(&id).is_some())
        }

        /// Seul un identifiant positif existe.
        async fn links(
            &self,
            content: &ProduitContent,
        ) -> Result<crate::domain::produit::ProduitLinks> {
            Ok(crate::domain::produit::ProduitLinks {
                categorie: Some(content.categorie_id)
                    .filter(|id| *id > 0)
                    .map(|id| id.to_string()),
                etiquettes: content
                    .etiquettes_ids
                    .iter()
                    .filter(|id| **id > 0)
                    .map(ToString::to_string)
                    .collect(),
            })
        }

        async fn categorie_choices(
            &self,
            _current: Option<i64>,
        ) -> Result<Vec<imbolo_runtime::input::Choice>> {
            Ok(Vec::new())
        }

        async fn etiquettes_choices(
            &self,
            _current: Vec<i64>,
        ) -> Result<Vec<imbolo_runtime::input::Choice>> {
            Ok(Vec::new())
        }

        fn photo(&self) -> &dyn imbolo_runtime::file::FileStore {
            unimplemented!("aucun fichier dans ces tests")
        }
    }

    fn content() -> ProduitContent {
        ProduitContent {
            nom: "Exemple".to_owned(),
            reference: "exemple".to_owned(),
            description: Some("Exemple".to_owned()),
            prix: "42.50".parse().unwrap(),
            stock: 42,
            etat: "en_vente".to_owned(),
            matiere: Some("Exemple".to_owned()),
            couleur: Some("#0f5c4a".to_owned()),
            parution: Some("2026-07-14".parse().unwrap()),
            fabricant: Some("https://example.org/exemple".to_owned()),
            categorie_id: 42,
            etiquettes_ids: vec![42],
        }
    }

    #[tokio::test]
    async fn cree_modifie_puis_supprime() {
        let service = ProduitService::new(Arc::new(MockProduitRepository::default()));
        let created = service.create(content()).await.unwrap();
        assert_eq!(service.find(created.id).await, Ok(created.clone()));
        assert_eq!(service.count(&ProduitSearch::default()).await, Ok(1));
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
        let repository = Arc::new(MockProduitRepository::default());
        let service = ProduitService::new(repository.clone());
        let search = ProduitSearch::default();
        service.list(&search, 0, u64::MAX).await.unwrap();
        assert_eq!(
            *repository.requested_size.lock().unwrap(),
            MAXIMUM_PAGE_SIZE
        );
        assert_eq!(service.list(&search, u64::MAX, 2).await, Ok(Vec::new()));
    }

    #[tokio::test]
    async fn refuse_un_contenu_invalide() {
        let service = ProduitService::new(Arc::new(MockProduitRepository::default()));
        for text in [" ".to_owned(), "x".repeat(81)] {
            let mut content = content();
            content.nom = text;
            let error = service.create(content).await.unwrap_err();
            assert_eq!(error.kind, ErrorKind::Invalid);
            assert!(error.fields.contains_key("nom"));
        }
    }

    #[tokio::test]
    async fn refuse_un_lien_inconnu() {
        let service = ProduitService::new(Arc::new(MockProduitRepository::default()));
        let mut content = content();
        content.categorie_id = -1;
        let error = service.create(content).await.unwrap_err();
        assert_eq!(error.kind, ErrorKind::Invalid);
        assert!(error.fields.contains_key("categorie_id"));
    }
}
