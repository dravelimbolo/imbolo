import { t } from "../../../api/language";
import type { Screen } from "../../../app/screen";

const form = async () => (await import("./formulaire")).Formulaire;

const screen: Screen = {
  title: t("{{title}}"),
  icon: "{{resource_icon}}",
  path: "{{module}}/{{plural}}",
  isPublic: {{is_public}},
{{screen_permission}}  routes: [
    {
      path: "",
      pathMatch: "full",
      title: `${t("{{title}}")} | {{project}}`,
      loadComponent: async () => (await import("./liste")).Liste,
    },
    {
      path: "ajout",
      title: `${t("{{label}}")} : ${t("ajout")} | {{project}}`,
      loadComponent: form,
    },
    {
      path: ":id",
      title: `${t("{{label}}")} : ${t("modification")} | {{project}}`,
      loadComponent: form,
    },
    {
      path: ":id/fiche",
      title: `${t("{{label}}")} | {{project}}`,
      loadComponent: async () => (await import("./fiche")).Fiche,
    },
    {
      path: ":id/suppression",
      title: `${t("{{label}}")} : ${t("suppression")} | {{project}}`,
      loadComponent: async () => (await import("./suppression")).Suppression,
    },
{{angular_file_routes}}  ],
};

export default screen;
