// @ts-check
import { defineConfig } from 'eslint/config';
import pluginVue from 'eslint-plugin-vue';
import tseslint from 'typescript-eslint';

export default defineConfig(
  { ignores: ['dist/', 'pkg/', 'coverage/', 'test-results/', 'playwright-report/'] },
  tseslint.configs.strictTypeChecked,
  tseslint.configs.stylisticTypeChecked,
  pluginVue.configs['flat/recommended'],
  // Formatting belongs to Prettier.
  pluginVue.configs['no-layout-rules'],
  {
    languageOptions: {
      parserOptions: {
        // Type-aware rules in .ts files and in the TypeScript blocks of .vue files alike.
        parser: tseslint.parser,
        project: ['./tsconfig.json', './tsconfig.worker.json', './tsconfig.node.json'],
        tsconfigRootDir: import.meta.dirname,
        extraFileExtensions: ['.vue'],
      },
    },
  },
  {
    rules: {
      // Coordinates and counts are written into SVG attributes, notation and labels.
      '@typescript-eslint/restrict-template-expressions': ['error', { allowNumber: true }],
    },
  },
  { files: ['**/*.js', '**/*.mjs'], extends: [tseslint.configs.disableTypeChecked] },
);
