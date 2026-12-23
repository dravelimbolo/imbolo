import type { Screen } from "../../../app/screen";

const form = async () => (await import("./formulaire")).Formulaire;

const screen: Screen = {
  title: "{{title}}",
  path: "{{module}}/{{plural}}",
  isPublic: {{is_public}},
  routes: [
    {
      path: "",
      pathMatch: "full",
      title: "{{title}} | {{project}}",
      loadComponent: async () => (await import("./liste")).Liste,
    },
    {
      path: "ajout",
      title: "{{label}} : ajout | {{project}}",
      loadComponent: form,
    },
    {
      path: ":id",
      title: "{{label}} : modification | {{project}}",
      loadComponent: form,
    },
    {
      path: ":id/suppression",
      title: "{{label}} : suppression | {{project}}",
      loadComponent: async () => (await import("./suppression")).Suppression,
    },
  ],
};

export default screen;
