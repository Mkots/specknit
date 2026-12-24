import { SpecknitReporter } from '@mkots/specknit-vitest'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  test: {
    includeTaskLocation: true,
    reporters: [new SpecknitReporter({ sourceId: 'orders', output: 'reports' })],
  },
})
