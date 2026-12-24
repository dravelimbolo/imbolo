import type { Routes } from "@angular/router";

import { t } from "../api/language";
import { accounts, screens } from "../generated/screens";
import { Accueil } from "../pages/accueil";
import { Introuvable } from "../pages/introuvable";
import { Reserve } from "./reserve";

export const routes: Routes = [
  {
    path: "",
    pathMatch: "full",
    component: Accueil,
    title: `${t("Bienvenue dans Imbolo")} | {{name}}`,
  },
  { path: "auth", children: accounts },
  ...screens.map(({ path, isPublic, routes }) => ({
    path,
    children: routes,
    ...(isPublic ? {} : { component: Reserve }),
  })),
  {
    path: "**",
    component: Introuvable,
    title: `${t("Page introuvable")} | {{name}}`,
  },
];
