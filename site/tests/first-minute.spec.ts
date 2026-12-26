import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test, type Page } from '@playwright/test';

const command = 'npm install -g specknit';
const install = (page: Page) => page.locator('[data-install]').first();

/** How much the layout has moved since the page opened, as browsers measure it. */
const shift = (page: Page) =>
  page.evaluate(
    () =>
      new Promise<number>((resolve) => {
        let sum = 0;
        new PerformanceObserver((list) => {
          for (const entry of list.getEntries()) sum += (entry as unknown as { value: number }).value;
        }).observe({ type: 'layout-shift', buffered: true });
        setTimeout(() => resolve(sum), 200);
      }),
  );

// [test:site/fr-001#1]
test('the first screen says what it is and how to install it', async ({ page }) => {
  for (const viewport of [
    { width: 360, height: 740 },
    { width: 1280, height: 720 },
  ]) {
    await page.setViewportSize(viewport);
    await page.goto('./');
    const sentence = page.getByText('specknit is spec-driven development for Claude Code in a single binary');
    await expect(sentence).toBeInViewport({ ratio: 1 });
    const line = install(page).getByText(command, { exact: true });
    await expect(line).toBeInViewport({ ratio: 1 });
    // The banner that asks for consent leaves both free.
    const banner = await page.locator('[data-consent]').boundingBox();
    for (const text of [sentence, line]) {
      const box = await text.boundingBox();
      expect((box?.y ?? Infinity) + (box?.height ?? 0)).toBeLessThan(banner?.y ?? 0);
    }
  }
});

// [test:site/fr-002#1]
test.describe('copying the command', () => {
  test('puts it into the clipboard and announces that', async ({ page, context }) => {
    await context.grantPermissions(['clipboard-read', 'clipboard-write']);
    await page.goto('./');
    await install(page).getByRole('button', { name: 'Copy the install command' }).click();
    await expect(install(page).getByRole('status')).toHaveText('Copied');
    expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(command);
  });

  test('selects it if the browser refuses', async ({ page }) => {
    await page.addInitScript(() => {
      navigator.clipboard.writeText = () => Promise.reject(new DOMException('no', 'NotAllowedError'));
    });
    await page.goto('./');
    await install(page).getByRole('button').click();
    await expect(install(page).getByRole('status')).toContainText('did not allow it');
    expect(await page.evaluate(() => getSelection()?.toString().trim())).toBe(command);
  });
});

// The output itself is compared with specknit in tests/site.rs.
// [test:site/fr-003-page#1]
test('the terminal shows the recorded output, and says that it is abridged', async ({ page }) => {
  const recorded = readFileSync(join(import.meta.dirname, '../src/content/trace.txt'), 'utf8');
  await page.goto('./');
  const terminal = page.locator('.terminal');
  await expect(terminal.locator('[data-typed]')).toHaveText('specknit trace');
  const shown = await terminal.locator('[data-step]').allTextContents();
  expect(shown).toEqual(recorded.trimEnd().split('\n').map((line) => line.trim()));
  await expect(terminal.locator('figcaption')).toContainText('abridged');
});

// [test:site/fr-004#1]
test.describe('the terminal', () => {
  test('plays once, stands still and moves nothing', async ({ page }) => {
    await page.goto('./');
    const last = page.locator('[data-step]').last();
    // The page starts without the line, so the animation is there.
    expect(await last.evaluate((line) => getComputedStyle(line).opacity)).toBe('0');
    const animations = await page.evaluate(() =>
      document.getAnimations().map((animation) => animation.effect?.getTiming().iterations),
    );
    expect(animations.length).toBeGreaterThan(1);
    expect(animations.every((iterations) => iterations === 1)).toBe(true);
    await expect(last).toHaveCSS('opacity', '1', { timeout: 10_000 });
    expect(await page.evaluate(() => document.getAnimations().some((a) => a.playState === 'running'))).toBe(false);
    expect(await shift(page)).toBeLessThan(0.01);
    // The measurement notices a move, or the line above would prove nothing.
    await page.locator('.terminal').evaluate((terminal) => (terminal.style.marginTop = '300px'));
    expect(await shift(page)).toBeGreaterThan(0.01);
  });

  test('is not moved by fonts that come late', async ({ page }) => {
    // Each system has other fonts of its own. A wide one shows the difference best.
    await page.route(/\/specknit\/($|.*\.css$)/, async (route) => {
      const response = await route.fetch();
      const body = (await response.text()).replace(/(ui-monospace|system-ui),\s*[\w-]+/g, 'monospace');
      await route.fulfill({ response, body });
    });
    let late = 0;
    await page.route(/\.woff2$/, async (route) => {
      await new Promise((resolve) => setTimeout(resolve, 600));
      late += 1;
      await route.continue();
    });
    await page.goto('./');
    await expect.poll(() => late).toBe(3);
    await page.evaluate(() => document.fonts.ready);
    expect(await shift(page)).toBeLessThan(0.01);
  });

  test('shows everything at once with reduced motion', async ({ page }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.goto('./');
    expect(await page.evaluate(() => document.getAnimations().length)).toBe(0);
    for (const line of await page.locator('[data-step]').all()) await expect(line).toHaveCSS('opacity', '1');
  });
});

/** The sample at both revisions, switched with the keyboard. */
async function switchRevision(page: Page): Promise<void> {
  const sample = page.locator('.thread');
  const linked = sample.getByText('Linked at #1').filter({ visible: true });
  const stale = sample.getByText('Stale: written for #1').filter({ visible: true });
  const id = sample.locator('.spec mark');

  for (const [name, tag] of [
    ['Code', '// [' + 'impl:greeting/fr-001#1]'],
    ['Test', '// [' + 'test:greeting/fr-001#1]'],
  ] as const) {
    const card = sample.locator('article', { has: page.getByRole('heading', { name, exact: true }) });
    await expect(card.locator('mark')).toHaveText(tag);
    await expect(card.locator('.state')).toBeVisible();
  }
  await expect(linked).toHaveCount(2);
  await expect(stale).toHaveCount(0);
  expect(await id.innerText()).toBe('`req:greeting/fr-001#1`');

  await sample.getByRole('radio', { name: '#1' }).focus();
  await page.keyboard.press('ArrowRight');
  await expect(sample.getByRole('radio', { name: '#2' })).toBeChecked();
  await expect(linked).toHaveCount(0);
  await expect(stale).toHaveCount(2);
  expect(await id.innerText()).toBe('`req:greeting/fr-001#2`');

  await sample.locator('label', { hasText: '#1' }).click();
  await expect(linked).toHaveCount(2);
  await expect(stale).toHaveCount(0);
}

// [test:site/fr-005#1]
test('raising the revision shows the code and the test as stale', async ({ page }) => {
  await page.goto('./');
  await switchRevision(page);
});

// [test:site/fr-006#1]
test.describe('without JavaScript', () => {
  test.use({ javaScriptEnabled: false });

  test('everything is there except for the copy button', async ({ page, browser, baseURL }) => {
    const scripted = await browser.newPage({ javaScriptEnabled: true });
    await scripted.goto(baseURL ?? '');
    await expect(scripted.locator('[data-copy]').first()).toBeVisible();
    // Without what only a script can do.
    await scripted.locator('[data-copy], [data-consent], [data-consent-change]').evaluateAll((all) => all.forEach((button) => button.remove()));
    const words = async (of: Page) => (await of.locator('body').innerText()).split(/\s+/);
    const expected = await words(scripted);
    await scripted.close();

    await page.goto('./');
    expect(await words(page)).toEqual(expected);
    await expect(page.getByRole('button')).toHaveCount(0);
    for (const text of await page.locator('main :is(h1, h2, h3), main p:not([role=status]):not(.space), td, li').all()) {
      await expect(text).toBeVisible();
      await expect(text).toHaveCSS('opacity', '1', { timeout: 10_000 });
    }
    await switchRevision(page);
  });
});
