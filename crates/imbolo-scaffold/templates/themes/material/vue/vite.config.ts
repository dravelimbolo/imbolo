import vue from "@vitejs/plugin-vue";
import { defineConfig } from "vitest/config";

const api = process.env.FW_API_URL ?? "http://127.0.0.1:3000";

export default defineConfig({
  // Le reste des adresses appartient à l'API et aux pages du serveur.
  base: "/app/",
  plugins: [vue()],
  // La politique de sécurité refuse les fichiers écrits dans la page.
  build: { assetsInlineLimit: 0 },
  server: {
    // Ni la base, ni les messages, ni les secrets du projet ne sont servis.
    fs: { allow: [".", "../interface/styles"] },
    // L'hôte reste celui du navigateur : l'application vérifie l'origine des requêtes.
    proxy: { "^/(?!app/)": { target: api, ws: true } },
  },
  test: {
    environment: "jsdom",
    setupFiles: "./src/test/setup.ts",
    // Vuetify importe ses styles : Vite doit les lire à la place de Node.
    server: { deps: { inline: ["vuetify"] } },
  },
});
