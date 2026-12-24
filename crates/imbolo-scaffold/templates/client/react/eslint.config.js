import js from "@eslint/js";
import hooks from "eslint-plugin-react-hooks";
import { defineConfig, globalIgnores } from "eslint/config";
import typescript from "typescript-eslint";

export default defineConfig([
  globalIgnores(["dist", "src/api/generated"]),
  {
    files: ["**/*.{ts,tsx}"],
    extends: [
      js.configs.recommended,
      typescript.configs.recommendedTypeChecked,
      hooks.configs.flat.recommended,
    ],
    languageOptions: {
      parserOptions: {
        projectService: true,
        tsconfigRootDir: import.meta.dirname,
      },
    },
    rules: {
      complexity: ["error", 15],
      "max-lines-per-function": ["error", { max: 90, skipBlankLines: true }],
    },
  },
  {
    // Une liste de champs, sans logique : sa longueur suit la ressource.
    files: ["**/Champs.tsx"],
    rules: { "max-lines-per-function": "off" },
  },
]);
