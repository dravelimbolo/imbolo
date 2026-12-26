//! Règles métier de Categorie.

/// Categorie enregistré.
#[derive(Debug, Clone, PartialEq)]
pub struct Categorie {
    pub id: i64,
    pub content: CategorieContent,
}

/// Informations choisies par l'utilisateur.
#[derive(Debug, Clone, PartialEq)]
pub struct CategorieContent {
    pub nom: String,
}

impl CategorieContent {
    /// Rend chaque champ incorrect avec son explication. Ajouter ici les règles du projet.
    #[must_use]
    pub fn errors(&self) -> Vec<(&'static str, String)> {
        let mut check = imbolo_runtime::rule::Check::new();
        check.text("nom", self.nom.as_str()).required().maximum(60);
        check.errors()
    }

    /// Champs différents dans `after`. Le journal garde leur nom, jamais leur valeur.
    #[must_use]
    pub fn changes(&self, after: &Self) -> Vec<&'static str> {
        // Un champ ajouté plus tard bloque la compilation ici, tant qu'il n'est pas comparé.
        let Self { nom: _ } = self;
        imbolo_runtime::journal::differences([("nom", self.nom != after.nom)])
    }
}

/// Critères d'une liste. Une valeur absente ne réduit rien.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CategorieSearch {
    /// Texte contenu dans `nom`.
    pub search: String,
    /// Sans ordre demandé, les éléments suivent celui de leur création.
    pub sort: Option<imbolo_runtime::input::Order<CategorieSort>>,
}

/// Colonnes qui peuvent ordonner une liste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CategorieSort {
    Id,
    Nom,
}

impl CategorieSort {
    /// Nom de chaque colonne dans une adresse.
    pub const ALL: [(&'static str, Self); 2] = [("id", Self::Id), ("nom", Self::Nom)];
}
