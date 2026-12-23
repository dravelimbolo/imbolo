import type { RouteRecordRaw } from "vue-router";

import { t } from "../../api/language";
import { sendsMessages } from "../../generated/settings";

const messages: RouteRecordRaw[] = [
  {
    path: "mot-de-passe/oubli",
    component: () => import("./MotDePasseOublie.vue"),
    meta: { title: t("Mot de passe oublié") },
  },
  {
    path: "mot-de-passe",
    component: () => import("./MotDePasseChoix.vue"),
    meta: { title: t("Choisir un mot de passe") },
  },
];

const routes: RouteRecordRaw[] = [
  {
    path: "connexion",
    component: () => import("./Connexion.vue"),
    meta: { title: t("Se connecter") },
  },
  {
    path: "inscription",
    component: () => import("./Inscription.vue"),
    meta: { title: t("Créer un compte") },
  },
  ...(sendsMessages ? messages : []),
];

export default routes;
