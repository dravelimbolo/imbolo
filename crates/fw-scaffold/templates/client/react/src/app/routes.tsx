import type { RouteObject } from "react-router";

import { t } from "../api/language";
import { accounts, screens } from "../generated/screens";
import { Accueil } from "../pages/Accueil";
import { Erreur } from "../pages/Erreur";
import { Introuvable } from "../pages/Introuvable";
import { Cadre } from "./Cadre";
import { Reserve } from "./Reserve";

const pages = (isPublic: boolean): RouteObject[] =>
  screens
    .filter((screen) => screen.isPublic === isPublic)
    .map(({ path, routes }) => ({ path, children: routes }));

export const routes: RouteObject[] = [
  {
    element: <Cadre />,
    hydrateFallbackElement: <p role="status">{t("Chargement…")}</p>,
    children: [
      {
        errorElement: <Erreur />,
        children: [
          { index: true, element: <Accueil /> },
          { path: "auth", children: accounts },
          ...pages(true),
          { element: <Reserve />, children: pages(false) },
          { path: "*", element: <Introuvable /> },
        ],
      },
    ],
  },
];
