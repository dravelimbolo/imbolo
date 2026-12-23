import type { Plugin } from "vue";
import { createVuetify } from "vuetify";
import { aliases, mdi } from "vuetify/iconsets/mdi-svg";

import tokens from "../../../interface/styles/tokens.css?raw";

const mark = document.querySelector<HTMLElement>("meta[property=csp-nonce]");

/** Vuetify calcule ses nuances : il lui faut les couleurs de tokens.css, pas leurs noms. */
function colors(css = "") {
  const read = (name: string) =>
    new RegExp(`--couleur-${name}: (#\\w+);`).exec(css)?.[1] ?? "#000000";
  return {
    background: read("fond"),
    surface: read("surface"),
    "on-background": read("texte"),
    "on-surface": read("texte"),
    primary: read("action"),
    "on-primary": read("action-texte"),
    error: read("erreur"),
    "on-error": read("erreur-texte"),
    success: read("succes"),
  };
}

const [light, dark] = tokens.split("@media");

/** Branche la bibliothèque de composants du thème. */
export const theme: Plugin = {
  install(app) {
    const vuetify = createVuetify({
      icons: { defaultSet: "mdi", aliases, sets: { mdi } },
      theme: {
        cspNonce: mark?.nonce,
        defaultTheme: "system",
        themes: {
          light: { dark: false, colors: colors(light) },
          dark: { dark: true, colors: colors(dark) },
        },
      },
    });
    app.use(vuetify);
  },
};
