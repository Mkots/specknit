import { defineConfig, devices } from "@playwright/test";

const port = 3210;

export default defineConfig({
  testDir: "tests",
  reporter: [["list"], ["@mkots/specknit-playwright", { sourceId: "e2e" }]],
  use: { baseURL: `http://127.0.0.1:${port}` },
  // Each test runs in both. A requirement is verified if it passes in both.
  // Both are the installed Google Chrome, and not the Chromium of Playwright.
  projects: [
    { name: "desktop", use: { ...devices["Desktop Chrome"], channel: "chrome" } },
    { name: "phone", use: { ...devices["Pixel 7"], channel: "chrome" } },
  ],
  webServer: {
    // The build of the app. Turborepo makes it before this task.
    command: "pnpm --filter @example/web start",
    env: { PORT: String(port) },
    url: `http://127.0.0.1:${port}`,
  },
});
