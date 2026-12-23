//! Fichiers de chaque client.

use fw_manifest::InterfaceKind;

type Files = &'static [(&'static str, &'static str)];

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
    "src/api/display.ts" from "src/api/display.ts",
    "src/api/form.ts" from "src/api/form.ts",
    "src/api/session.ts" from "src/api/session.ts",
    "src/app/app.test.ts" from "src/app/app.test.ts",
    "src/test/api.ts" from "src/test/api.ts",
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
    "src/pages/Erreur.tsx" from "src/pages/Erreur.tsx",
    "src/pages/Introuvable.tsx" from "src/pages/Introuvable.tsx",
    "src/test/app.tsx" from "src/test/app.tsx",
    "src/test/setup.ts" from "src/test/setup.ts",
    "src/ui/index.ts" from "src/ui/index.ts",
    "src/ui/Alerte.tsx" from "src/ui/Alerte.tsx",
    "src/ui/Bouton.tsx" from "src/ui/Bouton.tsx",
    "src/ui/Carte.tsx" from "src/ui/Carte.tsx",
    "src/ui/Champ.tsx" from "src/ui/Champ.tsx",
    "src/ui/EtatVide.tsx" from "src/ui/EtatVide.tsx",
    "src/ui/Tableau.tsx" from "src/ui/Tableau.tsx",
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
    "src/app/create.ts" from "src/app/create.ts",
    "src/app/notice.ts" from "src/app/notice.ts",
    "src/app/queries.ts" from "src/app/queries.ts",
    "src/app/routes.ts" from "src/app/routes.ts",
    "src/app/screen.ts" from "src/app/screen.ts",
    "src/app/session.ts" from "src/app/session.ts",
    "src/env.d.ts" from "src/env.d.ts",
    "src/main.ts" from "src/main.ts",
    "src/pages/Accueil.vue" from "src/pages/Accueil.vue",
    "src/pages/Erreur.vue" from "src/pages/Erreur.vue",
    "src/pages/Introuvable.vue" from "src/pages/Introuvable.vue",
    "src/test/app.ts" from "src/test/app.ts",
    "src/test/setup.ts" from "src/test/setup.ts",
    "src/ui/Alerte.vue" from "src/ui/Alerte.vue",
    "src/ui/Bouton.vue" from "src/ui/Bouton.vue",
    "src/ui/Carte.vue" from "src/ui/Carte.vue",
    "src/ui/Case.vue" from "src/ui/Case.vue",
    "src/ui/Champ.vue" from "src/ui/Champ.vue",
    "src/ui/EtatVide.vue" from "src/ui/EtatVide.vue",
    "src/ui/Libelle.vue" from "src/ui/Libelle.vue",
    "src/ui/LienBouton.vue" from "src/ui/LienBouton.vue",
    "src/ui/OuiNon.vue" from "src/ui/OuiNon.vue",
    "src/ui/Tableau.vue" from "src/ui/Tableau.vue",
    "src/ui/genre.ts" from "src/ui/genre.ts",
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
    "Formulaire.vue" from "resource/Formulaire.vue",
    "Liste.vue" from "resource/Liste.vue",
    "Suppression.vue" from "resource/Suppression.vue",
    "queries.ts" from "resource/queries.ts",
    "routes.ts" from "resource/routes.ts",
];

/// Fichiers propres à un framework.
pub(super) struct Kit {
    pub project: Files,
    pub accounts: Files,
    pub resource: Files,
}

/// Rend `None` pour des écrans rendus par le serveur.
pub(super) fn kit(kind: InterfaceKind) -> Option<Kit> {
    match kind {
        InterfaceKind::Server => None,
        InterfaceKind::React => Some(Kit {
            project: REACT,
            accounts: REACT_ACCOUNTS,
            resource: REACT_RESOURCE,
        }),
        InterfaceKind::Vue => Some(Kit {
            project: VUE,
            accounts: VUE_ACCOUNTS,
            resource: VUE_RESOURCE,
        }),
    }
}
