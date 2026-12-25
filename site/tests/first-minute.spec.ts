import { expect, test, type Page } from '@playwright/test';

const command = 'npm install -g specknit';
const install = (page: Page) => page.locator('[data-install]').first();

/** Move of the layout since the page opened, as browsers measure it. */
const shift = (page: Page) =>
  page.evaluate(
    () =>
      new Promise<number>((resolve) => {
        let sum = 0;
        const observer = new PerformanceObserver(() => {});
        observer.observe({ type: 'layout-shift', buffered: true });
        setTimeout(() => {
          for (const entry of observer.takeRecords()) sum += (entry as unknown as { value: number }).value;
          resolve(sum);
        }, 100);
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
    await expect(install(page).getByText(command, { exact: true })).toBeInViewport({ ratio: 1 });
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
  test.use({ javaScriptEnabled: false, contextOptions: { reducedMotion: 'reduce' } });

  test('everything is there except for the copy button', async ({ page }) => {
    await page.goto('./');
    await expect(page.getByRole('button')).toHaveCount(0);
    for (const text of await page.locator('h1, h2, h3, main p:not([role=status]):not(.space), td, li').all()) {
      await expect(text).toBeVisible();
      await expect(text).toHaveCSS('opacity', '1');
    }
    await switchRevision(page);
  });
});
