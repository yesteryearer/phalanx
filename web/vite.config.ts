import vue from '@vitejs/plugin-vue';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [vue()],
  worker: { format: 'es' },
  test: {
    // The owner uses this machine while tests run: at most two workers, and never a watch mode.
    maxWorkers: 2,
    projects: [
      {
        extends: true,
        test: {
          name: 'logic',
          include: ['src/**/*.test.ts', 'tests/*.test.ts'],
          exclude: ['**/*.dom.test.ts'],
          environment: 'node',
        },
      },
      {
        extends: true,
        test: {
          name: 'components',
          include: ['src/**/*.dom.test.ts', 'tests/*.dom.test.ts'],
          environment: 'jsdom',
        },
      },
      {
        // The real module from web/pkg (npm run wasm), answering through the worker's own host.
        extends: true,
        test: {
          name: 'contract',
          include: ['tests/contract/**/*.test.ts'],
          environment: 'node',
        },
      },
    ],
  },
});
