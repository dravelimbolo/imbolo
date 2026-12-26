import { t } from "../../../api/language";
import type { Screen } from "../../../app/screen";

const form = () => import("./Formulaire.vue");

const screen: Screen = {
  title: t("{{title}}"),
  icon: "{{resource_icon}}",
  path: "{{module}}/{{plural}}",
  isPublic: {{is_public}},
{{screen_permission}}  routes: [
    {
      path: "",
      component: () => import("./Liste.vue"),
      meta: { title: t("{{title}}") },
    },
    { path: "ajout", component: form, meta: { title: `${t("{{label}}")} : ${t("ajout")}` } },
    {
      path: ":id",
      component: form,
      props: true,
      meta: { title: `${t("{{label}}")} : ${t("modification")}` },
    },
    {
      path: ":id/fiche",
      component: () => import("./Fiche.vue"),
      props: true,
      meta: { title: t("{{label}}") },
    },
    {
      path: ":id/suppression",
      component: () => import("./Suppression.vue"),
      props: true,
      meta: { title: `${t("{{label}}")} : ${t("suppression")}` },
    },
{{vue_file_routes}}  ],
};

export default screen;
