//! Stockage de Produit et ses migrations.

use std::sync::Arc;

use async_trait::async_trait;
use imbolo_data::files::{self, Files};
use imbolo_data::join::Join;
use imbolo_data::links::{self, Target};
use imbolo_data::migration::{Migrations, prelude::*, schema};
use imbolo_data::sea_orm::{
    self, ActiveValue::Set, DatabaseConnection, PaginatorTrait, QuerySelect, QueryTrait,
    TransactionTrait, entity::prelude::*,
};
use imbolo_runtime::file::FileStore;

use crate::application::produit::ProduitRepository;
use crate::domain::produit::{Produit, ProduitContent, ProduitLinks, ProduitSearch, ProduitSort};

const TABLE: &str = "catalogue_produits";
const PHOTO_TABLE: &str = "catalogue_produits_photo";

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "catalogue_produits")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    pub nom: String,
    pub reference: String,
    pub description: Option<String>,
    pub prix: imbolo_data::decimal::DecimalColumn<2>,
    pub stock: i64,
    pub etat: String,
    pub matiere: Option<String>,
    pub couleur: Option<String>,
    pub parution: Option<imbolo_data::time::DateColumn>,
    pub fabricant: Option<String>,
    pub categorie_id: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

impl From<Model> for Produit {
    fn from(row: Model) -> Self {
        Self {
            id: row.id,
            content: ProduitContent {
                nom: row.nom,
                reference: row.reference,
                description: row.description,
                prix: row.prix.into(),
                stock: row.stock,
                etat: row.etat,
                matiere: row.matiere,
                couleur: row.couleur,
                parution: row.parution.map(Into::into),
                fabricant: row.fabricant,
                categorie_id: row.categorie_id,
                etiquettes_ids: Vec::new(),
            },
            links: ProduitLinks::default(),
            photo: None,
        }
    }
}

fn row(content: ProduitContent) -> ActiveModel {
    ActiveModel {
        nom: Set(content.nom),
        reference: Set(content.reference),
        description: Set(content.description),
        prix: Set(content.prix.into()),
        stock: Set(content.stock),
        etat: Set(content.etat),
        matiere: Set(content.matiere),
        couleur: Set(content.couleur),
        parution: Set(content.parution.map(Into::into)),
        fabricant: Set(content.fabricant),
        categorie_id: Set(content.categorie_id),
        ..Default::default()
    }
}

/// Nomme le champ dont la valeur est déjà prise.
fn refused(cause: &DbErr) -> imbolo_runtime::Error {
    imbolo_data::unique::error(cause, TABLE, &["reference"])
}

/// Lien vers Categorie, avec le nom affiché pour chaque élément.
const CATEGORIE_LINK: Target<super::categorie::Entity> = Target {
    id: super::categorie::Column::Id,
    order: super::categorie::Column::Nom,
    name: |row| (row.id, row.nom),
};

/// Lien vers Etiquette, avec le nom affiché pour chaque élément.
const ETIQUETTE_LINK: Target<super::etiquette::Entity> = Target {
    id: super::etiquette::Column::Id,
    order: super::etiquette::Column::Nom,
    name: |row| (row.id, row.nom),
};

/// Liens vers Etiquette, dans leur propre table.
const ETIQUETTES_JOIN: Join = Join::new("catalogue_produits_etiquettes");

/// Éléments qui répondent aux critères.
fn matching(search: &ProduitSearch) -> sea_orm::Select<Entity> {
    imbolo_data::search::containing(
        Entity::find(),
        &search.search,
        [
            Column::Nom,
            Column::Reference,
            Column::Description,
            Column::Matiere,
            Column::Fabricant,
        ],
    )
    .apply_if(search.etat.as_deref(), |query, value| {
        query.filter(Column::Etat.eq(value))
    })
    .apply_if(search.categorie_id, |query, value| {
        query.filter(Column::CategorieId.eq(value))
    })
    .apply_if(search.etiquettes_ids, |query, value| {
        query.filter(Column::Id.in_subquery(ETIQUETTES_JOIN.items(value)))
    })
}

/// Colonne de la table pour chaque ordre possible.
fn column(sort: ProduitSort) -> Column {
    match sort {
        ProduitSort::Id => Column::Id,
        ProduitSort::Nom => Column::Nom,
        ProduitSort::Reference => Column::Reference,
        ProduitSort::Prix => Column::Prix,
        ProduitSort::Stock => Column::Stock,
        ProduitSort::Etat => Column::Etat,
        ProduitSort::Matiere => Column::Matiere,
        ProduitSort::Couleur => Column::Couleur,
        ProduitSort::Parution => Column::Parution,
        ProduitSort::Fabricant => Column::Fabricant,
    }
}

/// Ouvre le stockage sur la base du module.
pub fn repository(database: DatabaseConnection) -> Arc<dyn ProduitRepository> {
    Arc::new(DatabaseProduitRepository {
        photo: Files::new(database.clone(), PHOTO_TABLE),
        database,
    })
}

struct DatabaseProduitRepository {
    database: DatabaseConnection,
    photo: Files,
}

impl DatabaseProduitRepository {
    /// Ajoute ce qui est lu dans d'autres tables, en une requête par champ.
    async fn complete(&self, rows: Vec<Model>) -> imbolo_runtime::Result<Vec<Produit>> {
        let categorie_names = CATEGORIE_LINK
            .names(&self.database, rows.iter().map(|row| row.categorie_id))
            .await?;
        let mut etiquettes_linked = ETIQUETTES_JOIN
            .read(
                &self.database,
                rows.iter().map(|row| row.id),
                &ETIQUETTE_LINK,
            )
            .await?;
        let mut photo = self
            .photo
            .describe(rows.iter().map(|row| row.id).collect())
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let etiquettes = etiquettes_linked.remove(&row.id).unwrap_or_default();
                let links = ProduitLinks {
                    categorie: categorie_names.get(&row.categorie_id).cloned(),
                    etiquettes: etiquettes.names,
                };
                let photo = photo.remove(&row.id);
                let mut item = Produit {
                    links,
                    photo,
                    ..row.into()
                };
                item.content.etiquettes_ids = etiquettes.ids;
                item
            })
            .collect())
    }
}

#[async_trait]
impl ProduitRepository for DatabaseProduitRepository {
    async fn list(
        &self,
        search: &ProduitSearch,
        page: u64,
        size: u64,
    ) -> imbolo_runtime::Result<Vec<Produit>> {
        let order = search
            .sort
            .map(|order| (column(order.column), order.is_descending));
        let query = imbolo_data::search::sorted(matching(search), order, Column::Id);
        let query = query.offset(page * size).limit(size);
        let rows = query
            .all(&self.database)
            .await
            .map_err(|e| imbolo_data::error(&e))?;
        self.complete(rows).await
    }

    async fn count(&self, search: &ProduitSearch) -> imbolo_runtime::Result<u64> {
        let total = matching(search).count(&self.database).await;
        total.map_err(|e| imbolo_data::error(&e))
    }

    async fn find(&self, id: i64) -> imbolo_runtime::Result<Option<Produit>> {
        let found = Entity::find_by_id(id).one(&self.database).await;
        let found = found.map_err(|e| imbolo_data::error(&e))?;
        Ok(self.complete(found.into_iter().collect()).await?.pop())
    }

    async fn insert(&self, content: ProduitContent) -> imbolo_runtime::Result<Produit> {
        let etiquettes_ids = content.etiquettes_ids.clone();
        let transaction = self
            .database
            .begin()
            .await
            .map_err(|e| imbolo_data::error(&e))?;
        let saved = row(content).insert(&transaction).await;
        let saved = saved.map_err(|e| refused(&e))?;
        ETIQUETTES_JOIN
            .replace(&transaction, saved.id, &etiquettes_ids)
            .await?;
        transaction
            .commit()
            .await
            .map_err(|e| imbolo_data::error(&e))?;
        let mut saved = self.complete(vec![saved]).await?;
        Ok(saved.remove(0))
    }

    async fn update(
        &self,
        id: i64,
        content: ProduitContent,
    ) -> imbolo_runtime::Result<Option<Produit>> {
        let etiquettes_ids = content.etiquettes_ids.clone();
        let transaction = self
            .database
            .begin()
            .await
            .map_err(|e| imbolo_data::error(&e))?;
        let mut row = row(content);
        row.id = Set(id);
        match row.update(&transaction).await {
            Ok(saved) => {
                ETIQUETTES_JOIN
                    .replace(&transaction, id, &etiquettes_ids)
                    .await?;
                transaction
                    .commit()
                    .await
                    .map_err(|e| imbolo_data::error(&e))?;
                Ok(self.complete(vec![saved]).await?.pop())
            }
            Err(DbErr::RecordNotUpdated | DbErr::RecordNotFound(_)) => Ok(None),
            Err(error) => Err(refused(&error)),
        }
    }

    async fn delete(&self, id: i64) -> imbolo_runtime::Result<bool> {
        let deleted = Entity::delete_by_id(id).exec(&self.database).await;
        Ok(deleted.map_err(|e| imbolo_data::error(&e))?.rows_affected > 0)
    }

    async fn links(&self, content: &ProduitContent) -> imbolo_runtime::Result<ProduitLinks> {
        Ok(ProduitLinks {
            categorie: CATEGORIE_LINK
                .name(&self.database, Some(content.categorie_id))
                .await?,
            etiquettes: ETIQUETTE_LINK
                .names(&self.database, content.etiquettes_ids.iter().copied())
                .await?
                .into_values()
                .collect(),
        })
    }

    async fn categorie_choices(
        &self,
        current: Option<i64>,
    ) -> imbolo_runtime::Result<Vec<imbolo_runtime::input::Choice>> {
        CATEGORIE_LINK.choices(&self.database, current).await
    }

    async fn etiquettes_choices(
        &self,
        current: Vec<i64>,
    ) -> imbolo_runtime::Result<Vec<imbolo_runtime::input::Choice>> {
        ETIQUETTE_LINK.choices(&self.database, current).await
    }

    fn photo(&self) -> &dyn FileStore {
        &self.photo
    }
}

/// Migrations de la table. Ajouter les suivantes à la fin, sans modifier celles déjà livrées.
pub fn migrations() -> Migrations {
    vec![Box::new(CreateTable)]
}

struct CreateTable;

impl MigrationName for CreateTable {
    fn name(&self) -> &'static str {
        "m20261226_013256_creer_produits"
    }
}

#[async_trait]
impl MigrationTrait for CreateTable {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let mut table = Table::create();
        table
            .table(Alias::new(TABLE))
            .col(schema::big_pk_auto("id"))
            .col(schema::string("nom"))
            .col(schema::string("reference"))
            .col(schema::text_null("description"))
            .col(schema::big_integer("prix"))
            .col(schema::big_integer("stock"))
            .col(schema::string("etat"))
            .col(schema::string_null("matiere"))
            .col(schema::string_null("couleur"))
            .col(schema::date_null("parution"))
            .col(schema::string_len_null("fabricant", 500))
            .col(schema::big_integer("categorie_id"))
            .foreign_key(&mut links::key(
                TABLE,
                "categorie_id",
                "catalogue_categories",
            ));
        manager.create_table(table).await?;
        links::create_index(manager, TABLE, "categorie_id").await?;
        ETIQUETTES_JOIN
            .create(manager, TABLE, "catalogue_etiquettes")
            .await?;
        imbolo_data::unique::create_index(manager, TABLE, "reference").await?;
        files::create_table(manager, PHOTO_TABLE, TABLE).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        files::drop_table(manager, PHOTO_TABLE).await?;
        ETIQUETTES_JOIN.drop(manager).await?;
        let mut table = Table::drop();
        manager
            .drop_table(table.table(Alias::new(TABLE)).to_owned())
            .await
    }
}
