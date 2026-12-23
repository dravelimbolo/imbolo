import type { Routes } from "@angular/router";

import { t } from "../../api/language";
import { sendsMessages } from "../../generated/settings";

const messages: Routes = [
  {
    path: "mot-de-passe/oubli",
    title: `${t("Mot de passe oublié")} | {{name}}`,
    loadComponent: async () =>
      (await import("./mot-de-passe-oublie")).MotDePasseOublie,
  },
  {
    path: "mot-de-passe",
    title: `${t("Choisir un mot de passe")} | {{name}}`,
    loadComponent: async () =>
      (await import("./mot-de-passe-choix")).MotDePasseChoix,
  },
];

const routes: Routes = [
  {
    path: "connexion",
    title: `${t("Se connecter")} | {{name}}`,
    loadComponent: async () => (await import("./connexion")).Connexion,
  },
  {
    path: "inscription",
    title: `${t("Créer un compte")} | {{name}}`,
    loadComponent: async () => (await import("./inscription")).Inscription,
  },
  ...(sendsMessages ? messages : []),
];

export default routes;
