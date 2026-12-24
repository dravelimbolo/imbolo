import type { RouteRecordRaw } from "vue-router";
import { RouterView } from "vue-router";

import { t } from "../api/language";
import { accounts, screens } from "../generated/screens";
import Accueil from "../pages/Accueil.vue";
import Introuvable from "../pages/Introuvable.vue";
import Reserve from "./Reserve.vue";

export const routes: RouteRecordRaw[] = [
  {
    path: "/",
    component: Accueil,
    meta: { title: t("Bienvenue dans Imbolo") },
  },
  { path: "/auth", component: RouterView, children: accounts },
  ...screens.map(({ path, isPublic, routes }) => ({
    path: `/${path}`,
    component: isPublic ? RouterView : Reserve,
    children: routes,
  })),
  {
    path: "/:reste(.*)*",
    component: Introuvable,
    meta: { title: t("Page introuvable") },
  },
];
