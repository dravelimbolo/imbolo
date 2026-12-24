// ESLint ne lit pas les fichiers .vue. vue-tsc, lui, vérifie leurs vrais types.
declare module "*.vue" {
  import type { Component } from "vue";

  const component: Component;
  export default component;
}
