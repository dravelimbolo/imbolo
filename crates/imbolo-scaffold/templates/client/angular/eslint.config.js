import js from "@eslint/js";
import angular from "angular-eslint";
import { defineConfig, globalIgnores } from "eslint/config";
import typescript from "typescript-eslint";

export default defineConfig([
  globalIgnores([".angular", "dist", "src/api/generated"]),
  {
    files: ["**/*.ts"],
    extends: [
      js.configs.recommended,
      typescript.configs.recommendedTypeChecked,
      angular.configs.tsRecommended,
    ],
    processor: angular.processInlineTemplates,
    languageOptions: {
      parserOptions: {
        projectService: true,
        tsconfigRootDir: import.meta.dirname,
      },
    },
    rules: {
      complexity: ["error", 15],
      "max-lines-per-function": ["error", { max: 90, skipBlankLines: true }],
      "@angular-eslint/component-selector": [
        "error",
        [
          { type: "element", prefix: "app", style: "kebab-case" },
          { type: "attribute", prefix: "app", style: "camelCase" },
        ],
      ],
    },
  },
  {
    files: ["**/*.html"],
    extends: [
      angular.configs.templateRecommended,
      angular.configs.templateAccessibility,
    ],
  },
]);
