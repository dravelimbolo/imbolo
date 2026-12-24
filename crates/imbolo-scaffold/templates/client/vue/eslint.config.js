import js from "@eslint/js";
import vue from "eslint-plugin-vue";
import { defineConfig, globalIgnores } from "eslint/config";
import typescript from "typescript-eslint";

export default defineConfig([
  globalIgnores(["dist", "src/api/generated"]),
  {
    files: ["**/*.{ts,vue}"],
    extends: [
      js.configs.recommended,
      typescript.configs.recommendedTypeChecked,
      vue.configs["flat/recommended"],
    ],
    languageOptions: {
      parserOptions: {
        parser: typescript.parser,
        projectService: true,
        tsconfigRootDir: import.meta.dirname,
        extraFileExtensions: [".vue"],
      },
    },
    rules: {
      complexity: ["error", 15],
      "max-lines-per-function": ["error", { max: 90, skipBlankLines: true }],
      // TypeScript connaît déjà les noms du navigateur.
      "no-undef": "off",
      // Les composants portent le même nom dans toutes les interfaces.
      "vue/multi-word-component-names": "off",
      "vue/require-default-prop": "off",
      // Prettier s'occupe de la mise en forme.
      "vue/html-indent": "off",
      "vue/html-self-closing": "off",
      "vue/max-attributes-per-line": "off",
      "vue/singleline-html-element-content-newline": "off",
      "vue/html-closing-bracket-newline": "off",
      "vue/multiline-html-element-content-newline": "off",
    },
  },
]);
