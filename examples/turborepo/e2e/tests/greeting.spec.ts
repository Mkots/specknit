import { expect, test } from "@playwright/test";

// [test:greeting/fr-002-page#1]
test("greets the world", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading")).toHaveText("Hello, world!");
});
