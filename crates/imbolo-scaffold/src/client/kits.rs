//! Fichiers de chaque client.

use imbolo_manifest::InterfaceKind;

use crate::resource::Shape;
use crate::theme::Files;

macro_rules! files {
    ($directory:literal: $($path:literal from $source:literal),* $(,)?) => {
        &[$((
            concat!("client/", $path),
            include_str!(concat!("../../templates/client/", $directory, "/", $source)),
        )),*]
    };
}

/// Fichiers sans lien avec un framework, les mêmes pour tous les clients.
pub(super) const COMMON: Files = files![
    "common":
    ".gitignore" from "gitignore.txt",
    ".prettierignore" from "prettierignore.txt",
    "openapi.json" from "openapi.json",
    "openapi-ts.config.ts" from "openapi-ts.config.ts",
    "src/api/call.ts" from "src/api/call.ts",
    "src/api/choices.ts" from "src/api/choices.ts",
    "src/api/choices.test.ts" from "src/api/choices.test.ts",
    "src/api/criteria.ts" from "src/api/criteria.ts",
    "src/api/criteria.test.ts" from "src/api/criteria.test.ts",
    "src/api/digits.test.ts" from "src/api/digits.test.ts",
    "src/api/digits.ts" from "src/api/digits.ts",
    "src/api/display.ts" from "src/api/display.ts",
    "src/api/form.ts" from "src/api/form.ts",
    "src/api/icons.ts" from "src/api/icons.ts",
    "src/api/icons.test.ts" from "src/api/icons.test.ts",
    "src/api/language.ts" from "src/api/language.ts",
    "src/api/language.test.ts" from "src/api/language.test.ts",
    "src/api/session.ts" from "src/api/session.ts",
    "src/app/app.test.ts" from "src/app/app.test.ts",
    "src/app/sections.ts" from "src/app/sections.ts",
    "src/app/sections.test.ts" from "src/app/sections.test.ts",
    "src/pages/accueil.test.ts" from "src/pages/accueil.test.ts",
    "src/pages/steps.ts" from "src/pages/steps.ts",
    "src/test/api.ts" from "src/test/api.ts",
    "src/test/language.ts" from "src/test/language.ts",
    "src/ui/classes.ts" from "src/ui/classes.ts",
    "src/ui/clipboard.ts" from "src/ui/clipboard.ts",
    "src/ui/styles.css" from "src/ui/styles.css",
];
pub(super) const COMMON_ACCOUNTS: Files = files![
    "common":
    "src/api/accounts.ts" from "auth/accounts.ts",
    "src/pages/auth/auth.test.ts" from "auth/auth.test.ts",
];

const REACT: Files = files![
    "react":
    "package.json" from "package.json",
    "package-lock.json" from "package-lock.json",
    "tsconfig.json" from "tsconfig.json",
    "vite.config.ts" from "vite.config.ts",
    "eslint.config.js" from "eslint.config.js",
    "index.html" from "index.html",
    "src/main.tsx" from "src/main.tsx",
    "src/app/App.tsx" from "src/app/App.tsx",
    "src/app/Cadre.tsx" from "src/app/Cadre.tsx",
    "src/app/Menu.tsx" from "src/app/Menu.tsx",
    "src/app/Reserve.tsx" from "src/app/Reserve.tsx",
    "src/app/routes.tsx" from "src/app/routes.tsx",
    "src/app/screen.ts" from "src/app/screen.ts",
    "src/app/session.ts" from "src/app/session.ts",
    "src/pages/Accueil.tsx" from "src/pages/Accueil.tsx",
    "src/pages/Copie.tsx" from "src/pages/Copie.tsx",
    "src/pages/Erreur.tsx" from "src/pages/Erreur.tsx",
    "src/pages/Introuvable.tsx" from "src/pages/Introuvable.tsx",
    "src/test/app.tsx" from "src/test/app.tsx",
    "src/test/setup.ts" from "src/test/setup.ts",
    "src/ui/index.ts" from "src/ui/index.ts",
    "src/ui/Alerte.tsx" from "src/ui/Alerte.tsx",
    "src/ui/Bouton.tsx" from "src/ui/Bouton.tsx",
    "src/ui/Carte.tsx" from "src/ui/Carte.tsx",
    "src/ui/Cases.tsx" from "src/ui/Cases.tsx",
    "src/ui/Champ.tsx" from "src/ui/Champ.tsx",
    "src/ui/Code.tsx" from "src/ui/Code.tsx",
    "src/ui/EtatVide.tsx" from "src/ui/EtatVide.tsx",
    "src/ui/Fichier.tsx" from "src/ui/Fichier.tsx",
    "src/ui/Icone.tsx" from "src/ui/Icone.tsx",
    "src/ui/Oeil.tsx" from "src/ui/Oeil.tsx",
    "src/ui/Pagination.tsx" from "src/ui/Pagination.tsx",
    "src/ui/Recherche.tsx" from "src/ui/Recherche.tsx",
    "src/ui/Tableau.tsx" from "src/ui/Tableau.tsx",
    "src/ui/Theme.tsx" from "src/ui/Theme.tsx",
    "src/ui/Vignette.tsx" from "src/ui/Vignette.tsx",
];
const REACT_ACCOUNTS: Files = files![
    "react":
    "src/pages/auth/routes.ts" from "auth/routes.ts",
    "src/pages/auth/Connexion.tsx" from "auth/Connexion.tsx",
    "src/pages/auth/Inscription.tsx" from "auth/Inscription.tsx",
    "src/pages/auth/MessageEnvoye.tsx" from "auth/MessageEnvoye.tsx",
    "src/pages/auth/MotDePasseChoix.tsx" from "auth/MotDePasseChoix.tsx",
    "src/pages/auth/MotDePasseOublie.tsx" from "auth/MotDePasseOublie.tsx",
];
/// Écrans d'une ressource, placés dans son dossier.
const REACT_RESOURCE: Files = files![
    "react":
    "Champs.tsx" from "resource/Champs.tsx",
    "Fiche.tsx" from "resource/Fiche.tsx",
    "Formulaire.tsx" from "resource/Formulaire.tsx",
    "Liste.tsx" from "resource/Liste.tsx",
    "Suppression.tsx" from "resource/Suppression.tsx",
    "queries.ts" from "resource/queries.ts",
    "routes.ts" from "resource/routes.ts",
];
pub(super) const COMMON_RESOURCE: Files = files![
    "common":
    "data.ts" from "resource/data.ts",
    "ecrans.test.ts" from "resource/test.ts",
];
/// Écran des fichiers, si la ressource en a.
pub(super) const COMMON_FILES: Files = files![
    "common":
    "fichiers.ts" from "resource/fichiers.ts",
    "fichiers.test.ts" from "resource/fichiers.test.ts",
];
const REACT_FILES: Files = files!["react": "Fichier.tsx" from "resource/Fichier.tsx"];
const VUE_FILES: Files = files!["vue": "Fichier.vue" from "resource/Fichier.vue"];
const ANGULAR_FILES: Files = files![
    "angular":
    "fichier.html" from "resource/fichier.html",
    "fichier.ts" from "resource/fichier.ts",
];

const VUE: Files = files![
    "vue":
    "eslint.config.js" from "eslint.config.js",
    "index.html" from "index.html",
    "package-lock.json" from "package-lock.json",
    "package.json" from "package.json",
    "src/app/App.vue" from "src/app/App.vue",
    "src/app/Deconnexion.vue" from "src/app/Deconnexion.vue",
    "src/app/Menu.vue" from "src/app/Menu.vue",
    "src/app/Reserve.vue" from "src/app/Reserve.vue",
    "src/app/Rubriques.vue" from "src/app/Rubriques.vue",
    "src/app/create.ts" from "src/app/create.ts",
    "src/app/notice.ts" from "src/app/notice.ts",
    "src/app/queries.ts" from "src/app/queries.ts",
    "src/app/routes.ts" from "src/app/routes.ts",
    "src/app/screen.ts" from "src/app/screen.ts",
    "src/app/session.ts" from "src/app/session.ts",
    "src/env.d.ts" from "src/env.d.ts",
    "src/main.ts" from "src/main.ts",
    "src/pages/Accueil.vue" from "src/pages/Accueil.vue",
    "src/pages/Copie.vue" from "src/pages/Copie.vue",
    "src/pages/Erreur.vue" from "src/pages/Erreur.vue",
    "src/pages/Introuvable.vue" from "src/pages/Introuvable.vue",
    "src/test/app.ts" from "src/test/app.ts",
    "src/test/setup.ts" from "src/test/setup.ts",
    "src/ui/Alerte.vue" from "src/ui/Alerte.vue",
    "src/ui/Apercu.vue" from "src/ui/Apercu.vue",
    "src/ui/Bouton.vue" from "src/ui/Bouton.vue",
    "src/ui/Carte.vue" from "src/ui/Carte.vue",
    "src/ui/Case.vue" from "src/ui/Case.vue",
    "src/ui/Cases.vue" from "src/ui/Cases.vue",
    "src/ui/Champ.vue" from "src/ui/Champ.vue",
    "src/ui/Code.vue" from "src/ui/Code.vue",
    "src/ui/Choix.vue" from "src/ui/Choix.vue",
    "src/ui/EtatVide.vue" from "src/ui/EtatVide.vue",
    "src/ui/Fichier.vue" from "src/ui/Fichier.vue",
    "src/ui/Icone.vue" from "src/ui/Icone.vue",
    "src/ui/Oeil.vue" from "src/ui/Oeil.vue",
    "src/ui/Libelle.vue" from "src/ui/Libelle.vue",
    "src/ui/LienBouton.vue" from "src/ui/LienBouton.vue",
    "src/ui/ListeDeroulante.vue" from "src/ui/ListeDeroulante.vue",
    "src/ui/OuiNon.vue" from "src/ui/OuiNon.vue",
    "src/ui/Pagination.vue" from "src/ui/Pagination.vue",
    "src/ui/Recherche.vue" from "src/ui/Recherche.vue",
    "src/ui/Tableau.vue" from "src/ui/Tableau.vue",
    "src/ui/Vignette.vue" from "src/ui/Vignette.vue",
    "src/ui/Zone.vue" from "src/ui/Zone.vue",
    "src/ui/theme.ts" from "src/ui/theme.ts",
    "src/ui/index.ts" from "src/ui/index.ts",
    "tsconfig.json" from "tsconfig.json",
    "vite.config.ts" from "vite.config.ts",
];
const VUE_ACCOUNTS: Files = files![
    "vue":
    "src/pages/auth/Connexion.vue" from "auth/Connexion.vue",
    "src/pages/auth/Inscription.vue" from "auth/Inscription.vue",
    "src/pages/auth/MessageEnvoye.vue" from "auth/MessageEnvoye.vue",
    "src/pages/auth/MotDePasseChoix.vue" from "auth/MotDePasseChoix.vue",
    "src/pages/auth/MotDePasseOublie.vue" from "auth/MotDePasseOublie.vue",
    "src/pages/auth/routes.ts" from "auth/routes.ts",
];
const VUE_RESOURCE: Files = files![
    "vue":
    "Fiche.vue" from "resource/Fiche.vue",
    "Formulaire.vue" from "resource/Formulaire.vue",
    "Liste.vue" from "resource/Liste.vue",
    "Suppression.vue" from "resource/Suppression.vue",
    "queries.ts" from "resource/queries.ts",
    "routes.ts" from "resource/routes.ts",
];

const ANGULAR: Files = files![
    "angular":
    "angular.json" from "angular.json",
    "eslint.config.js" from "eslint.config.js",
    "package-lock.json" from "package-lock.json",
    "package.json" from "package.json",
    ".prettierrc" from "prettierrc.txt",
    "proxy.conf.js" from "proxy.conf.js",
    "src/app/app.config.ts" from "src/app/app.config.ts",
    "src/app/app.html" from "src/app/app.html",
    "src/app/app.routes.ts" from "src/app/app.routes.ts",
    "src/app/app.ts" from "src/app/app.ts",
    "src/app/deconnexion.ts" from "src/app/deconnexion.ts",
    "src/app/menu.html" from "src/app/menu.html",
    "src/app/menu.ts" from "src/app/menu.ts",
    "src/app/queries.ts" from "src/app/queries.ts",
    "src/app/reserve.ts" from "src/app/reserve.ts",
    "src/app/screen.ts" from "src/app/screen.ts",
    "src/app/session.ts" from "src/app/session.ts",
    "src/files.d.ts" from "src/files.d.ts",
    // Angular refuse un fichier placé hors du dossier du client.
    "src/icone.svg" from "../../interface/styles/icone.svg",
    "src/icone-nuit.svg" from "../../interface/styles/bienvenue/symbole-nuit.svg",
    "src/index.html" from "src/index.html",
    "src/main.ts" from "src/main.ts",
    "src/pages/accueil.html" from "src/pages/accueil.html",
    "src/pages/accueil.ts" from "src/pages/accueil.ts",
    "src/pages/copie.ts" from "src/pages/copie.ts",
    "src/pages/erreur.ts" from "src/pages/erreur.ts",
    "src/pages/introuvable.ts" from "src/pages/introuvable.ts",
    "src/test/app.ts" from "src/test/app.ts",
    "src/test/setup.ts" from "src/test/setup.ts",
    "src/ui/alerte.ts" from "src/ui/alerte.ts",
    "src/ui/bouton.ts" from "src/ui/bouton.ts",
    "src/ui/carte.ts" from "src/ui/carte.ts",
    "src/ui/cases.ts" from "src/ui/cases.ts",
    "src/ui/champ.ts" from "src/ui/champ.ts",
    "src/ui/code.ts" from "src/ui/code.ts",
    "src/ui/etat-vide.ts" from "src/ui/etat-vide.ts",
    "src/ui/fichier.ts" from "src/ui/fichier.ts",
    "src/ui/icone.ts" from "src/ui/icone.ts",
    "src/ui/oeil.ts" from "src/ui/oeil.ts",
    "src/ui/index.ts" from "src/ui/index.ts",
    "src/ui/tableau.ts" from "src/ui/tableau.ts",
    "src/ui/pagination.ts" from "src/ui/pagination.ts",
    "src/ui/recherche.ts" from "src/ui/recherche.ts",
    "src/ui/theme.ts" from "src/ui/theme.ts",
    "tsconfig.json" from "tsconfig.json",
];
const ANGULAR_ACCOUNTS: Files = files![
    "angular":
    "src/pages/auth/connexion.html" from "auth/connexion.html",
    "src/pages/auth/connexion.ts" from "auth/connexion.ts",
    "src/pages/auth/inscription.html" from "auth/inscription.html",
    "src/pages/auth/inscription.ts" from "auth/inscription.ts",
    "src/pages/auth/message-envoye.ts" from "auth/message-envoye.ts",
    "src/pages/auth/mot-de-passe-choix.html" from "auth/mot-de-passe-choix.html",
    "src/pages/auth/mot-de-passe-choix.ts" from "auth/mot-de-passe-choix.ts",
    "src/pages/auth/mot-de-passe-oublie.html" from "auth/mot-de-passe-oublie.html",
    "src/pages/auth/mot-de-passe-oublie.ts" from "auth/mot-de-passe-oublie.ts",
    "src/pages/auth/routes.ts" from "auth/routes.ts",
];
const ANGULAR_RESOURCE: Files = files![
    "angular":
    "fiche.html" from "resource/fiche.html",
    "fiche.ts" from "resource/fiche.ts",
    "formulaire.html" from "resource/formulaire.html",
    "formulaire.ts" from "resource/formulaire.ts",
    "liste.html" from "resource/liste.html",
    "liste.ts" from "resource/liste.ts",
    "queries.ts" from "resource/queries.ts",
    "routes.ts" from "resource/routes.ts",
    "suppression.html" from "resource/suppression.html",
    "suppression.ts" from "resource/suppression.ts",
];

const fn react_elements(shape: Shape) -> Files {
    match shape {
        Shape::Pictures => files!["react": "Elements.tsx" from "resource/elements/grille.tsx"],
        Shape::Tiles => files!["react": "Elements.tsx" from "resource/elements/tuiles.tsx"],
        Shape::Table => files!["react": "Elements.tsx" from "resource/elements/tableau.tsx"],
    }
}

const fn vue_elements(shape: Shape) -> Files {
    match shape {
        Shape::Pictures => files!["vue": "Elements.vue" from "resource/elements/grille.vue"],
        Shape::Tiles => files!["vue": "Elements.vue" from "resource/elements/tuiles.vue"],
        Shape::Table => files!["vue": "Elements.vue" from "resource/elements/tableau.vue"],
    }
}

const fn angular_elements(shape: Shape) -> Files {
    match shape {
        Shape::Pictures => {
            files!["angular": "elements.html" from "resource/elements/grille.html", "elements.ts" from "resource/elements/grille.ts"]
        }
        Shape::Tiles => {
            files!["angular": "elements.html" from "resource/elements/tuiles.html", "elements.ts" from "resource/elements/tuiles.ts"]
        }
        Shape::Table => {
            files!["angular": "elements.html" from "resource/elements/tableau.html", "elements.ts" from "resource/elements/tableau.ts"]
        }
    }
}

/// Fichiers propres à un framework.
pub(super) struct Kit {
    pub project: Files,
    pub accounts: Files,
    pub resource: Files,
    pub files: Files,
    /// Éléments d'une liste, selon la forme qui leur convient.
    pub elements: fn(Shape) -> Files,
}

/// Rend `None` pour des écrans rendus par le serveur.
pub(super) fn kit(kind: InterfaceKind) -> Option<Kit> {
    match kind {
        InterfaceKind::Server => None,
        InterfaceKind::React => Some(Kit {
            project: REACT,
            accounts: REACT_ACCOUNTS,
            resource: REACT_RESOURCE,
            files: REACT_FILES,
            elements: react_elements,
        }),
        InterfaceKind::Vue => Some(Kit {
            project: VUE,
            accounts: VUE_ACCOUNTS,
            resource: VUE_RESOURCE,
            files: VUE_FILES,
            elements: vue_elements,
        }),
        InterfaceKind::Angular => Some(Kit {
            project: ANGULAR,
            accounts: ANGULAR_ACCOUNTS,
            resource: ANGULAR_RESOURCE,
            files: ANGULAR_FILES,
            elements: angular_elements,
        }),
    }
}
