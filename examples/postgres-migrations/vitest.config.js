import { SpecknitReporter } from '@mkots/specknit-vitest';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    include: ['checks/*.test.js'],
    // specknit finds the test at a tag by its place.
    includeTaskLocation: true,
    reporters: ['default', new SpecknitReporter({ sourceId: 'migrations' })],
  },
});
