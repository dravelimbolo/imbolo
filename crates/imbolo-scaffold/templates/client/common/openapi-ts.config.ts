import { defineConfig } from "@hey-api/openapi-ts";

// openapi.json vient de l'application : le mettre à jour avec fw generate client.
export default defineConfig({
  input: "./openapi.json",
  // La sonde n'est pas sous /api/v1 et ne sert qu'à un outil de surveillance.
  parser: { filters: { operations: { exclude: ["GET /health"] } } },
  output: "./src/api/generated",
  plugins: ["@hey-api/client-fetch", "@hey-api/typescript", "@hey-api/sdk"],
});
