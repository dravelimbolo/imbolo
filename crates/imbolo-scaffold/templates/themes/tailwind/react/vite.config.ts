import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

const api = process.env.FW_API_URL ?? "http://127.0.0.1:3000";

export default defineConfig({
  // Le reste des adresses appartient à l'API et aux pages du serveur.
  base: "/app/",
  plugins: [react(), tailwindcss()],
  // La politique de sécurité refuse les fichiers écrits dans la page.
  build: { assetsInlineLimit: 0 },
  server: {
    // Ni la base, ni les messages, ni les secrets du projet ne sont servis.
    fs: { allow: [".", "../interface/styles"] },
    // L'hôte reste celui du navigateur : l'application vérifie l'origine des requêtes.
    proxy: { "^/(?!app/)": { target: api, ws: true } },
  },
  test: { environment: "jsdom", setupFiles: "./src/test/setup.ts" },
});
