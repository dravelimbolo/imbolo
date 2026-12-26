//! Règles métier de Produit.

/// Valeurs possibles de `etat`.
pub const ETAT_CHOICES: [&str; 2] = ["en_vente", "en_pause"];

/// Produit enregistré.
#[derive(Debug, Clone, PartialEq)]
pub struct Produit {
    pub id: i64,
    pub content: ProduitContent,
    /// Noms des éléments liés, lus avec l'élément.
    pub links: ProduitLinks,
    /// Fichier joint, envoyé à part.
    pub photo: Option<imbolo_runtime::file::FileInfo>,
}

/// Noms des éléments liés. Rien si aucun élément n'est lié.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProduitLinks {
    pub categorie: Option<String>,
    pub etiquettes: Vec<String>,
}

/// Informations choisies par l'utilisateur.
#[derive(Debug, Clone, PartialEq)]
pub struct ProduitContent {
    pub nom: String,
    pub reference: String,
    pub description: Option<String>,
    pub prix: imbolo_runtime::decimal::Decimal<2>,
    pub stock: i64,
    pub etat: String,
    pub matiere: Option<String>,
    pub couleur: Option<String>,
    pub parution: Option<imbolo_runtime::time::Date>,
    pub fabricant: Option<String>,
    pub categorie_id: i64,
    pub etiquettes_ids: Vec<i64>,
}

impl ProduitContent {
    /// Rend chaque champ incorrect avec son explication. Ajouter ici les règles du projet.
    #[must_use]
    pub fn errors(&self) -> Vec<(&'static str, String)> {
        let mut check = imbolo_runtime::rule::Check::new();
        check.text("nom", self.nom.as_str()).required().maximum(80);
        check
            .text("reference", self.reference.as_str())
            .required()
            .maximum(100)
            .slug();
        check
            .text("description", self.description.as_deref())
            .maximum(10_000);
        check.decimal("prix", self.prix).minimum(0);
        check.number("stock", self.stock).minimum(0);
        check
            .text("etat", self.etat.as_str())
            .required()
            .one_of(&ETAT_CHOICES);
        check.text("matiere", self.matiere.as_deref()).maximum(60);
        check.text("couleur", self.couleur.as_deref()).color();
        check
            .text("fabricant", self.fabricant.as_deref())
            .maximum(500)
            .url();
        check.links("etiquettes_ids", &self.etiquettes_ids);
        check.errors()
    }

    /// Champs différents dans `after`. Le journal garde leur nom, jamais leur valeur.
    #[must_use]
    pub fn changes(&self, after: &Self) -> Vec<&'static str> {
        // Un champ ajouté plus tard bloque la compilation ici, tant qu'il n'est pas comparé.
        let Self {
            nom: _,
            reference: _,
            description: _,
            prix: _,
            stock: _,
            etat: _,
            matiere: _,
            couleur: _,
            parution: _,
            fabricant: _,
            categorie_id: _,
            etiquettes_ids: _,
        } = self;
        imbolo_runtime::journal::differences([
            ("nom", self.nom != after.nom),
            ("reference", self.reference != after.reference),
            ("description", self.description != after.description),
            ("prix", self.prix != after.prix),
            ("stock", self.stock != after.stock),
            ("etat", self.etat != after.etat),
            ("matiere", self.matiere != after.matiere),
            ("couleur", self.couleur != after.couleur),
            ("parution", self.parution != after.parution),
            ("fabricant", self.fabricant != after.fabricant),
            ("categorie_id", self.categorie_id != after.categorie_id),
            (
                "etiquettes_ids",
                self.etiquettes_ids
                    .iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    != after
                        .etiquettes_ids
                        .iter()
                        .collect::<std::collections::BTreeSet<_>>(),
            ),
        ])
    }
}

/// Critères d'une liste. Une valeur absente ne réduit rien.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProduitSearch {
    /// Texte contenu dans `nom`, `reference`, `description`, `matiere`, `fabricant`.
    pub search: String,
    /// Sans ordre demandé, les éléments suivent celui de leur création.
    pub sort: Option<imbolo_runtime::input::Order<ProduitSort>>,
    pub etat: Option<String>,
    pub categorie_id: Option<i64>,
    pub etiquettes_ids: Option<i64>,
}

/// Colonnes qui peuvent ordonner une liste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProduitSort {
    Id,
    Nom,
    Reference,
    Prix,
    Stock,
    Etat,
    Matiere,
    Couleur,
    Parution,
    Fabricant,
}

impl ProduitSort {
    /// Nom de chaque colonne dans une adresse.
    pub const ALL: [(&'static str, Self); 10] = [
        ("id", Self::Id),
        ("nom", Self::Nom),
        ("reference", Self::Reference),
        ("prix", Self::Prix),
        ("stock", Self::Stock),
        ("etat", Self::Etat),
        ("matiere", Self::Matiere),
        ("couleur", Self::Couleur),
        ("parution", Self::Parution),
        ("fabricant", Self::Fabricant),
    ];
}
