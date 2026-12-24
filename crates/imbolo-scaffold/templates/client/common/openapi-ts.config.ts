import { defineConfig } from "@hey-api/openapi-ts";

// openapi.json vient de l'application : le mettre à jour avec fw generate client.
export default defineConfig({
  input: "./openapi.json",
  output: "./src/api/generated",
  plugins: ["@hey-api/client-fetch", "@hey-api/typescript", "@hey-api/sdk"],
});
