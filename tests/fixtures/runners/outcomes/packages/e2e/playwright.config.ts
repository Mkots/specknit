import { defineConfig } from '@playwright/test'

export default defineConfig({
  testDir: 'tests',
  reporter: [['@mkots/specknit-playwright', { sourceId: 'e2e', output: 'reports' }]],
  retries: 1,
  projects: [{ name: 'desktop' }, { name: 'mobile' }],
})
