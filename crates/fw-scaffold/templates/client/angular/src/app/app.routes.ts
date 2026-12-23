import type { Routes } from "@angular/router";

import { accounts, screens } from "../generated/screens";
import { Accueil } from "../pages/accueil";
import { Introuvable } from "../pages/introuvable";
import { Reserve } from "./reserve";

export const routes: Routes = [
  { path: "", pathMatch: "full", component: Accueil, title: "Accueil | {{name}}" },
  { path: "auth", children: accounts },
  ...screens.map(({ path, isPublic, routes }) => ({
    path,
    children: routes,
    ...(isPublic ? {} : { component: Reserve }),
  })),
  {
    path: "**",
    component: Introuvable,
    title: "Page introuvable | {{name}}",
  },
];
