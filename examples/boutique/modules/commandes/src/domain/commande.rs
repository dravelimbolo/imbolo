//! Règles métier de Commande.

/// Commande enregistré.
#[derive(Debug, Clone, PartialEq)]
pub struct Commande {
    pub id: i64,
    pub content: CommandeContent,
}

/// Informations choisies par l'utilisateur.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandeContent {
    pub reference: String,
    pub produit: i64,
    pub article: String,
    pub quantite: i64,
    pub total: imbolo_runtime::decimal::Decimal<2>,
    pub passee_le: imbolo_runtime::time::Instant,
}

impl CommandeContent {
    /// Rend chaque champ incorrect avec son explication. Ajouter ici les règles du projet.
    #[must_use]
    pub fn errors(&self) -> Vec<(&'static str, String)> {
        let mut check = imbolo_runtime::rule::Check::new();
        check
            .text("reference", self.reference.as_str())
            .required()
            .maximum(40);
        check.number("produit", self.produit).minimum(1);
        check
            .text("article", self.article.as_str())
            .required()
            .maximum(80);
        check.number("quantite", self.quantite).minimum(1);
        check.decimal("total", self.total).minimum(0);
        check.errors()
    }
}

/// Critères d'une liste. Une valeur absente ne réduit rien.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommandeSearch {
    /// Texte contenu dans `reference`, `article`.
    pub search: String,
    /// Sans ordre demandé, les éléments suivent celui de leur création.
    pub sort: Option<imbolo_runtime::input::Order<CommandeSort>>,
}

/// Colonnes qui peuvent ordonner une liste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandeSort {
    Id,
    Reference,
    Produit,
    Article,
    Quantite,
    Total,
    PasseeLe,
}

impl CommandeSort {
    /// Nom de chaque colonne dans une adresse.
    pub const ALL: [(&'static str, Self); 7] = [
        ("id", Self::Id),
        ("reference", Self::Reference),
        ("produit", Self::Produit),
        ("article", Self::Article),
        ("quantite", Self::Quantite),
        ("total", Self::Total),
        ("passee_le", Self::PasseeLe),
    ];
}
