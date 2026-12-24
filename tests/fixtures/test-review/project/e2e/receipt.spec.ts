import { test } from "@playwright/test";
import { expectReceipt } from "@shop/test-kit";

// [test:shop/fr-008#1]
test("receipt", async ({ page }) => {
  await page.goto("/receipt/7");
  await expectReceipt(page, { number: 7, total: "11.90" });
});
