import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test, type Page } from '@playwright/test';
import { cutOff, violations } from './layout';

const recorded = ['1-current', '2-raised', '3-tagged', '4-failed', '5-passed', '6-reviewed'].map((name) =>
  readFileSync(join(import.meta.dirname, '../src/content/states', `${name}.txt`), 'utf8'),
);
/** What trace, verify and gate say, from issue 122. The second verify fails because the trace does. */
const results = [
  ['passes', 'passes', 'passes'],
  ['fails', 'fails', 'fails'],
  ['passes', 'fails', 'fails'],
  ['passes', 'fails', 'fails'],
  ['passes', 'passes', 'fails'],
  ['passes', 'passes', 'passes'],
];
const states = (page: Page) => page.locator('[data-state]');
const step = (page: Page, index: number) => page.locator('.steps input').nth(index);

/** The state shows its files, its output and its results. */
async function shows(page: Page, index: number): Promise<void> {
  const state = states(page).nth(index);
  await expect(state).toBeVisible();
  const [files = '', runs = ''] = (recorded[index] ?? '').split(/\$ ([\s\S]*)/);
  const blocks = (text: string, mark: string) =>
    text.split(mark).filter(Boolean).map((part) => part.slice(part.indexOf('\n') + 1).trimEnd());
  const text = async (selector: string) => (await state.locator(selector).allTextContents()).map((shown) => shown.trimEnd());
  expect(await text('.files pre')).toEqual(blocks(files, '== '));
  expect(await text('.window pre')).toEqual(blocks(runs, '$ '));
  expect(await text('.window .command code')).toEqual(['specknit trace', 'specknit verify', 'specknit gate']);
  const wanted = results[index]?.map((result, i) => `${['trace', 'verify', 'gate'][i]} ${result}`);
  await expect(state.locator('.results li')).toHaveText(wanted?.map((result) => new RegExp(`${result}$`)) ?? []);
}

// The output itself is compared with specknit in tests/site.rs.
// [test:site/fr-022-page#1]
test.describe('the states of a feature', () => {
  test('are shown one at a time, with a pointer and with the keyboard', async ({ page }) => {
    await page.goto('./');
    const section = page.locator('.states');
    await expect(section.locator('.intro')).toContainText('has the rule require_current_review = true.');
    await expect(section).toContainText('Real output of specknit, abridged and with shortened paths');
    await expect(states(page)).toHaveCount(6);

    await step(page, 0).focus();
    for (let index = 0; index < 6; index += 1) {
      if (index > 0) await page.keyboard.press('ArrowRight');
      await expect(step(page, index)).toBeChecked();
      await expect(states(page).filter({ visible: true })).toHaveCount(1);
      await shows(page, index);
    }
    // What changed is marked, and nothing is in the first state.
    await expect(states(page).nth(0).locator('mark')).toHaveCount(0);
    await expect(states(page).nth(1).locator('mark')).toHaveText(['`req:greeting/fr-001#2`', /time of day/]);

    await page.locator('.steps label').nth(3).click();
    await expect(states(page).filter({ visible: true })).toHaveCount(1);
    await shows(page, 3);
  });

  test('fit on a phone and are accessible', async ({ page }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.goto('./');
    await page.getByRole('button', { name: 'Decline' }).click();
    for (const width of [320, 360, 1280]) {
      await page.setViewportSize({ width, height: 800 });
      await page.goto('./');
      for (let index = 0; index < 6; index += 1) {
        const label = page.locator('.steps label').nth(index);
        await label.click();
        await expect(states(page).nth(index)).toBeVisible();
        expect(await cutOff(page), `state ${index + 1} at ${width} pixels`).toEqual({ page: 0, elements: [] });
        const box = await label.boundingBox();
        expect(Math.min(box?.width ?? 0, box?.height ?? 0)).toBeGreaterThanOrEqual(24);
      }
    }
    for (let index = 0; index < 6; index += 1) {
      await page.locator('.steps label').nth(index).click();
      expect(await violations(page), `state ${index + 1}`).toEqual([]);
    }
  });

  test.describe('without JavaScript', () => {
    test.use({ javaScriptEnabled: false });

    test('follow each other', async ({ page }) => {
      await page.goto('./');
      await expect(page.locator('.steps')).toBeHidden();
      for (let index = 0; index < 6; index += 1) await shows(page, index);
      expect(await cutOff(page)).toEqual({ page: 0, elements: [] });
    });
  });
});
