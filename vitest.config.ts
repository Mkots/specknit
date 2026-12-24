import { SpecknitReporter } from '@mkots/specknit-vitest';
import { defineConfig } from 'vitest/config';

// Tests of the packages. They need `pnpm run build`, as they run what is published.
export default defineConfig({
  test: {
    include: ['packages/*/test/*.test.ts'],
    includeTaskLocation: true,
    // each test starts a runner
    testTimeout: 60_000,
    hookTimeout: 60_000,
    reporters: ['default', new SpecknitReporter({ sourceId: 'reporters' })],
  },
});
