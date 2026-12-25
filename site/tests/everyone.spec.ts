import AxeBuilder from '@axe-core/playwright';
import { expect, test } from '@playwright/test';

// [test:site/fr-009#1]
test('nothing is cut off or scrolls sideways', async ({ page }) => {
  // The widths at which the layout changes, a phone, and larger screens.
  for (const width of [320, 360, 704, 768, 896, 992, 1024, 1440]) {
    await page.setViewportSize({ width, height: 800 });
    await page.goto('./');
    for (const revision of ['1', '2']) {
      await page.locator(`label[for=revision-${revision}]`).click();
      const wide = await page.evaluate(() => {
        const limit = document.documentElement.clientWidth;
        const found = [...document.querySelectorAll<HTMLElement>('body *')].filter((element) => {
          if (element.closest('.unseen, svg') || !element.getClientRects().length) return false;
          const box = element.getBoundingClientRect();
          const { overflowX, overflowY, clipPath } = getComputedStyle(element);
          // The heads of the table are for screen readers only where the table has no columns.
          if (clipPath !== 'none' || element.closest('thead')?.clientWidth === 1) return false;
          const clipped =
            (overflowX !== 'visible' && element.scrollWidth > element.clientWidth) ||
            (overflowY !== 'visible' && element.scrollHeight > element.clientHeight);
          return box.right > limit + 0.5 || box.left < -0.5 || clipped;
        });
        return {
          page: document.documentElement.scrollWidth - limit,
          elements: found.map((element) => `${element.tagName}.${element.className}`),
        };
      });
      expect(wide, `at ${width} pixels, revision ${revision}`).toEqual({ page: 0, elements: [] });
    }
  }
});

// [test:site/fr-010#1]
test.describe('accessibility', () => {
  test.use({ contextOptions: { reducedMotion: 'reduce' } });

  test('has no violation that axe finds', async ({ page }) => {
    for (const width of [360, 1280]) {
      await page.setViewportSize({ width, height: 800 });
      await page.goto('./');
      for (const revision of ['1', '2']) {
        await page.locator(`label[for=revision-${revision}]`).click();
        const { violations } = await new AxeBuilder({ page })
          .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22a', 'wcag22aa'])
          .analyze();
        expect(violations.map((v) => [v.id, v.nodes.map((n) => n.html)])).toEqual([]);
      }
    }
  });

  test('reaches everything with the keyboard, and shows where the focus is', async ({ page }) => {
    await page.goto('./');
    // A group of radio buttons is one stop.
    const stops = await page.locator('a[href], button:visible, input:checked').count();
    const seen = new Set<string>();
    for (let i = 0; i < stops; i += 1) {
      await page.keyboard.press('Tab');
      const focus = await page.evaluate(() => {
        const element = document.activeElement as HTMLElement;
        // The label stands for a radio button that is not shown itself.
        const shown = element instanceof HTMLInputElement ? (element.nextElementSibling as HTMLElement) : element;
        const index = [...document.querySelectorAll('*')].indexOf(element);
        const { outlineStyle, outlineWidth, outlineColor } = getComputedStyle(shown);
        const box = shown.getBoundingClientRect();
        const onScreen = box.top >= 0 && box.bottom <= innerHeight && box.left >= 0 && box.right <= innerWidth;
        // Not behind the banner that asks for consent, either.
        const top = document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2);
        const free = shown.contains(top) || Boolean(top?.contains(shown));
        return { index: String(index), text: shown.innerText, outlineStyle, outlineColor, onScreen: onScreen && free, width: Number.parseFloat(outlineWidth) };
      });
      expect(focus.outlineStyle, focus.text).toBe('solid');
      expect(focus.outlineColor, focus.text).toBe('rgb(250, 47, 49)');
      expect(focus.onScreen, focus.text).toBe(true);
      expect(focus.width, focus.text).toBeGreaterThanOrEqual(2);
      seen.add(focus.index);
    }
    expect(seen.size).toBe(stops);
  });

  test('copies with the keyboard', async ({ page, context }) => {
    await context.grantPermissions(['clipboard-read', 'clipboard-write']);
    await page.goto('./');
    const install = page.locator('[data-install]').first();
    await install.getByRole('button').focus();
    await page.keyboard.press('Enter');
    await expect(install.getByRole('status')).toHaveText('Copied');
  });
});

// [test:site/fr-011#2]
test('without consent, loads nothing from other hosts, sets no cookies and stays light', async ({ page, context, baseURL }) => {
  const hosts = new Set<string>();
  let weight = 0;
  const bodies: Promise<void>[] = [];
  page.on('request', (request) => hosts.add(new URL(request.url()).host));
  page.on('response', (response) => {
    // What the browser has already has no body.
    if (response.status() === 304) return;
    bodies.push(response.body().then((body) => void (weight += body.length)));
  });
  await page.goto('./', { waitUntil: 'networkidle' });
  await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
  await page.waitForLoadState('networkidle');
  await Promise.all(bodies);
  expect(weight).toBeLessThan(300_000);

  // The same after declining, now and on the next visit.
  await page.getByRole('button', { name: 'Decline' }).click();
  await page.reload({ waitUntil: 'networkidle' });
  await expect(page.locator('[data-consent]')).toBeHidden();
  hosts.delete('');
  expect([...hosts]).toEqual([new URL(baseURL ?? '').host]);
  expect(await context.cookies()).toEqual([]);
  // The fonts are the ones of the page.
  expect(await page.evaluate(() => [...document.fonts].filter((font) => font.status === 'loaded').length)).toBe(3);
});
