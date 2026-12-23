import { VueQueryPlugin } from "@tanstack/vue-query";
import { createApp } from "vue";
import { createRouter, type RouterHistory } from "vue-router";

import { t } from "../api/language";
import { theme } from "../ui/theme";
import App from "./App.vue";
import { turnPage } from "./notice";
import { createQueries } from "./queries";
import { routes } from "./routes";

/** Assemble le client. Les tests lui donnent un historique en mémoire. */
export function create(history: RouterHistory) {
  const router = createRouter({
    history,
    routes,
    scrollBehavior: (_to, _from, saved) => saved ?? { top: 0 },
  });
  router.afterEach((to, _from, failure) => {
    if (failure) return;
    document.title = `${to.meta.title ?? t("Accueil")} | {{name}}`;
    turnPage();
  });
  const app = createApp(App);
  app.use(router).use(theme);
  app.use(VueQueryPlugin, { queryClient: createQueries() });
  return { app, router };
}
