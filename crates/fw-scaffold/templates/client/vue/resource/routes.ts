import type { Screen } from "../../../app/screen";

const form = () => import("./Formulaire.vue");

const screen: Screen = {
  title: "{{title}}",
  path: "{{module}}/{{plural}}",
  isPublic: {{is_public}},
  routes: [
    {
      path: "",
      component: () => import("./Liste.vue"),
      meta: { title: "{{title}}" },
    },
    { path: "ajout", component: form, meta: { title: "{{label}} : ajout" } },
    {
      path: ":id",
      component: form,
      props: true,
      meta: { title: "{{label}} : modification" },
    },
    {
      path: ":id/suppression",
      component: () => import("./Suppression.vue"),
      props: true,
      meta: { title: "{{label}} : suppression" },
    },
  ],
};

export default screen;
