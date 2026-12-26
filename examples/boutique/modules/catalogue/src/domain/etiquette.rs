//! Règles métier de Etiquette.

/// Etiquette enregistré.
#[derive(Debug, Clone, PartialEq)]
pub struct Etiquette {
    pub id: i64,
    pub content: EtiquetteContent,
}

/// Informations choisies par l'utilisateur.
#[derive(Debug, Clone, PartialEq)]
pub struct EtiquetteContent {
    pub nom: String,
}

impl EtiquetteContent {
    /// Rend chaque champ incorrect avec son explication. Ajouter ici les règles du projet.
    #[must_use]
    pub fn errors(&self) -> Vec<(&'static str, String)> {
        let mut check = imbolo_runtime::rule::Check::new();
        check.text("nom", self.nom.as_str()).required().maximum(40);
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
pub struct EtiquetteSearch {
    /// Texte contenu dans `nom`.
    pub search: String,
    /// Sans ordre demandé, les éléments suivent celui de leur création.
    pub sort: Option<imbolo_runtime::input::Order<EtiquetteSort>>,
}

/// Colonnes qui peuvent ordonner une liste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EtiquetteSort {
    Id,
    Nom,
}

impl EtiquetteSort {
    /// Nom de chaque colonne dans une adresse.
    pub const ALL: [(&'static str, Self); 2] = [("id", Self::Id), ("nom", Self::Nom)];
}
