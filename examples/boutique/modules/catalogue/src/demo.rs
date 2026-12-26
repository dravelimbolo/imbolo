//! Objets de la boutique, ajoutés seulement par `fw demo`.

use std::collections::BTreeMap;

use imbolo_data::sea_orm::DatabaseConnection;
use imbolo_runtime::decimal::Decimal;
use imbolo_runtime::file::File;
use imbolo_runtime::time::Date;
use imbolo_runtime::{Error, ErrorKind, Result};

use crate::adapters::persistence;
use crate::application::{categorie, etiquette, produit};
use crate::domain::categorie::CategorieContent;
use crate::domain::etiquette::EtiquetteContent;
use crate::domain::produit::ProduitContent;

/// 1er janvier 2026, en jours depuis 1970.
const FIRST_DAY: i64 = 20_454;
const CATEGORIES: [&str; 5] = [
    "Mobilier",
    "Luminaires",
    "Décoration",
    "Textile",
    "Art de la table",
];
const LABELS: [&str; 4] = ["Fait main", "Bois", "Édition limitée", "Nouveau"];

/// Un objet à vendre, avec sa photo.
struct Item {
    slug: &'static str,
    name: &'static str,
    category: &'static str,
    labels: &'static [&'static str],
    description: &'static str,
    material: &'static str,
    color: &'static str,
    price: i64,
    stock: i64,
    is_on_sale: bool,
    photo: &'static [u8],
}

const ITEMS: [Item; 6] = [
    Item {
        slug: "chaise-en-chene",
        name: "Chaise en chêne",
        category: "Mobilier",
        labels: &["Bois", "Fait main"],
        description: "Une assise large et un dossier courbé. Le bois est huilé à la main.",
        material: "Chêne massif",
        color: "#c08a4e",
        price: 8_900,
        stock: 8,
        is_on_sale: true,
        photo: include_bytes!("../images/chaise.png"),
    },
    Item {
        slug: "lampe-de-bureau",
        name: "Lampe de bureau",
        category: "Luminaires",
        labels: &["Nouveau"],
        description: "Un bras orientable et une lumière chaude pour travailler le soir.",
        material: "Métal peint",
        color: "#0f5c4a",
        price: 5_900,
        stock: 40,
        is_on_sale: true,
        photo: include_bytes!("../images/lampe.png"),
    },
    Item {
        slug: "vase-en-gres",
        name: "Vase en grès",
        category: "Décoration",
        labels: &["Fait main", "Édition limitée"],
        description: "Tourné puis émaillé dans un petit atelier. Chaque pièce est unique.",
        material: "Grès",
        color: "#7d8f86",
        price: 3_200,
        stock: 3,
        is_on_sale: true,
        photo: include_bytes!("../images/vase.png"),
    },
    Item {
        slug: "tapis-tisse",
        name: "Tapis tissé",
        category: "Textile",
        labels: &["Fait main"],
        description: "Un tissage épais, doux sous les pieds, dans des tons naturels.",
        material: "Laine",
        color: "#b5654a",
        price: 12_500,
        stock: 0,
        is_on_sale: true,
        photo: include_bytes!("../images/tapis.png"),
    },
    Item {
        slug: "etagere-murale",
        name: "Étagère murale",
        category: "Mobilier",
        labels: &["Bois"],
        description: "Trois niveaux pour les livres et les plantes. Les fixations sont fournies.",
        material: "Frêne",
        color: "#d2a56d",
        price: 14_900,
        stock: 6,
        is_on_sale: false,
        photo: include_bytes!("../images/etagere.png"),
    },
    Item {
        slug: "theiere-en-fonte",
        name: "Théière en fonte",
        category: "Art de la table",
        labels: &["Nouveau"],
        description: "Elle garde le thé chaud longtemps. Le filtre se retire pour le nettoyage.",
        material: "Fonte émaillée",
        color: "#2e3b3a",
        price: 4_800,
        stock: 17,
        is_on_sale: true,
        photo: include_bytes!("../images/theiere.png"),
    },
];

/// Ajoute les objets, avec les règles du métier. Rend `false` si le module contient déjà des données.
///
/// # Errors
///
/// Renvoie l'erreur du premier objet refusé.
pub async fn create(database: DatabaseConnection) -> Result<bool> {
    let categories = categorie::service(persistence::categorie::repository(database.clone()));
    let labels = etiquette::service(persistence::etiquette::repository(database.clone()));
    let products = produit::service(persistence::produit::repository(database));
    let existing = categories.count(&Default::default()).await?
        + labels.count(&Default::default()).await?
        + products.count(&Default::default()).await?;
    if existing > 0 {
        return Ok(false);
    }
    let mut ids = BTreeMap::new();
    for name in CATEGORIES {
        let nom = name.to_owned();
        ids.insert(name, categories.create(CategorieContent { nom }).await?.id);
    }
    for name in LABELS {
        let nom = name.to_owned();
        ids.insert(name, labels.create(EtiquetteContent { nom }).await?.id);
    }
    for (day, item) in (FIRST_DAY..).zip(&ITEMS) {
        let saved = products.create(item.content(&ids, day)?).await?;
        let photo = File::new(&format!("{}.png", item.slug), item.photo.to_vec())?;
        products.photo().write(saved.id, photo).await?;
    }
    Ok(true)
}

impl Item {
    fn content(&self, ids: &BTreeMap<&str, i64>, day: i64) -> Result<ProduitContent> {
        let id = |name: &str| {
            let message = format!("{name} est absent des exemples");
            ids.get(name)
                .copied()
                .ok_or_else(|| Error::new(ErrorKind::Internal, message))
        };
        let state = if self.is_on_sale {
            "en_vente"
        } else {
            "en_pause"
        };
        Ok(ProduitContent {
            nom: self.name.to_owned(),
            reference: self.slug.to_owned(),
            description: Some(self.description.to_owned()),
            prix: Decimal::from_units(self.price),
            stock: self.stock,
            etat: state.to_owned(),
            matiere: Some(self.material.to_owned()),
            couleur: Some(self.color.to_owned()),
            parution: Some(Date::from_days(day)?),
            fabricant: None,
            categorie_id: id(self.category)?,
            etiquettes_ids: self
                .labels
                .iter()
                .map(|name| id(name))
                .collect::<Result<_>>()?,
        })
    }
}
