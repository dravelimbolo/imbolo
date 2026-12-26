import { t } from "../../../api/language";
import type { Screen } from "../../../app/screen";

const form = async () => ({
  Component: (await import("./Formulaire")).Formulaire,
});

const screen: Screen = {
  title: t("{{title}}"),
  icon: "{{resource_icon}}",
  path: "{{module}}/{{plural}}",
  isPublic: {{is_public}},
{{screen_permission}}  routes: [
    {
      index: true,
      lazy: async () => ({ Component: (await import("./Liste")).Liste }),
    },
    { path: "ajout", lazy: form },
    { path: ":id", lazy: form },
    {
      path: ":id/fiche",
      lazy: async () => ({ Component: (await import("./Fiche")).Fiche }),
    },
    {
      path: ":id/suppression",
      lazy: async () => ({
        Component: (await import("./Suppression")).Suppression,
      }),
    },
{{react_file_routes}}  ],
};

export default screen;
