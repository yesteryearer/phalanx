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
          include: ['src/**/*.test.ts', 'tests/**/*.test.ts'],
          environment: 'node',
        },
      },
    ],
  },
});
