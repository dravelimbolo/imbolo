import type { RouteObject } from "react-router";

import { sendsMessages } from "../../generated/settings";

const messages: RouteObject[] = [
  {
    path: "mot-de-passe/oubli",
    lazy: async () => ({
      Component: (await import("./MotDePasseOublie")).MotDePasseOublie,
    }),
  },
  {
    path: "mot-de-passe",
    lazy: async () => ({
      Component: (await import("./MotDePasseChoix")).MotDePasseChoix,
    }),
  },
];

const routes: RouteObject[] = [
  {
    path: "connexion",
    lazy: async () => ({ Component: (await import("./Connexion")).Connexion }),
  },
  {
    path: "inscription",
    lazy: async () => ({
      Component: (await import("./Inscription")).Inscription,
    }),
  },
  ...(sendsMessages ? messages : []),
];

export default routes;
