//! Droits exigés par les modules. Fichier généré par fw, ne pas modifier.

use imbolo_auth::Scope;

pub const ALL: &[Scope] = &[
    Scope {
        title: "Administration",
        permissions: &["administration.ouvrir"],
    },
    Scope {
        title: "Catégories",
        permissions: &[
            "catalogue.categories.ajouter",
            "catalogue.categories.modifier",
            "catalogue.categories.supprimer",
        ],
    },
    Scope {
        title: "Étiquettes",
        permissions: &[
            "catalogue.etiquettes.ajouter",
            "catalogue.etiquettes.modifier",
            "catalogue.etiquettes.supprimer",
        ],
    },
    Scope {
        title: "Produits",
        permissions: &[
            "catalogue.produits.ajouter",
            "catalogue.produits.modifier",
            "catalogue.produits.supprimer",
        ],
    },
    Scope {
        title: "Commandes",
        permissions: &["commandes.commandes.voir"],
    },
];
