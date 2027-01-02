import { defineConfig, devices } from '@playwright/test';

const address = 'http://localhost:4327/specknit/';

// Tests of the built page: `mise run site` builds it before.
export default defineConfig({
  testDir: 'tests',
  forbidOnly: Boolean(process.env.CI),
  // No test depends on another one.
  fullyParallel: true,
  workers: '100%',
  reporter: [['list'], ['@mkots/specknit-playwright', { sourceId: 'site' }]],
  use: {
    baseURL: address,
    // A Chromium that is installed already, instead of the one of Playwright.
    launchOptions: { executablePath: process.env.CHROMIUM_PATH },
  },
  projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'] } }],
  webServer: {
    // `--ignore-lock` keeps it in the foreground, also when an agent runs the tests.
    command: 'pnpm exec astro preview --port 4327 --ignore-lock',
    url: address,
    reuseExistingServer: false,
  },
});
