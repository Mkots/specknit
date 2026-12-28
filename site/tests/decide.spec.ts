import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from '@playwright/test';

const root = join(import.meta.dirname, '../..');
const repository = 'https://github.com/Mkots/specknit';

// [test:site/fr-007#3]
test('presents features, and compares with Spec Kit without hiding limits', async ({ page }) => {
  await page.goto('./');
  const features = page.locator('[data-feature]');
  const count = await features.count();
  expect(count).toBeGreaterThanOrEqual(4);
  expect(count).toBeLessThanOrEqual(6);
  for (const feature of await features.all()) {
    await expect(feature.getByRole('heading')).not.toBeEmpty();
    await expect(feature.getByRole('link')).toHaveAttribute('href', /^\/specknit\/docs\/[a-z-]+\/[a-z-]+\/$/);
  }

  await expect(features.first()).toContainText('A pass does not prove that the tests are good');
  await expect(page.locator('body')).not.toContainText('ready to merge');

  const section = page.locator('section', { has: page.getByRole('heading', { name: 'specknit and Spec Kit' }) });
  const extensions = section.getByRole('row', { name: /Extensions and presets/ });
  await expect(extensions.getByRole('cell').nth(0)).toContainText('None');
  await expect(extensions.getByRole('cell').nth(1)).toContainText('Yes');
  await expect(section.locator('time')).toHaveAttribute('datetime', /^\d{4}-\d{2}-\d{2}$/);
  await expect(section).toContainText(/Checked on \d{1,2} \w+ \d{4}/);
  await expect(section).toContainText('Claude Code is the only agent with skills');
  await expect(section.getByRole('link', { name: 'the checks need no agent' })).toHaveAttribute('href', /\/docs\/guides\/without-the-skills\/$/);
  await expect(section).toContainText('before version 1.0');
});

/** The anchors that GitHub makes from the headings of a document. */
function anchors(path: string): string[] {
  const text = readFileSync(join(root, path), 'utf8').replace(/^(```|~~~)[\s\S]*?^\1/gm, '');
  return [...text.matchAll(/^#{1,6} (.+)$/gm)].map(([, heading = '']) =>
    heading
      .toLowerCase()
      .replace(/[^\p{L}\p{N}\s_-]/gu, '')
      .trim()
      .replace(/ /g, '-'),
  );
}

// [test:site/fr-008#2]
test('every link leads somewhere', async ({ page, request }) => {
  await page.goto('./');
  const targets = await page.locator('a[href]').evaluateAll((all) => all.map((a) => (a as HTMLAnchorElement).href));
  for (const wanted of [new URL('docs/', page.url()).href, 'https://www.npmjs.com/package/specknit', `${repository}/releases`, repository]) {
    expect(targets).toContain(wanted);
  }

  const here = new URL(page.url());
  const inRepository = new RegExp(`^${repository}(?:/(?:blob|tree)/main/([^#]+))?(?:#(.+))?$`);
  let checked = 0;
  for (const target of new Set(targets)) {
    const url = new URL(target);
    if (url.origin === here.origin) {
      if (url.pathname !== '/specknit/') {
        expect(url.pathname, target).toMatch(/^\/specknit\/(docs\/|demo\.mp4$)/);
        const answer = await request.get(url.href);
        expect(answer.status(), target).toBe(200);
        if (url.hash) expect(await answer.text(), target).toContain(`id="${url.hash.slice(1)}"`);
        continue;
      }
      if (url.hash) await expect(page.locator(url.hash), target).toHaveCount(1);
      continue;
    }
    expect(url.protocol, target).toBe('https:');
    const [match, path = 'README.md', section] = inRepository.exec(target) ?? [];
    if (!match) continue;
    expect(existsSync(join(root, path)), target).toBe(true);
    if (section) expect(anchors(path), target).toContain(section);
    checked += 1;
  }
  expect(checked).toBeGreaterThan(4);

  // What the page loads is below the path, too.
  const files = await page
    .locator('link[href]:not([rel=canonical]), script[src], img[src]')
    .evaluateAll((all) => all.map((e) => (e as HTMLImageElement).src || (e as HTMLLinkElement).href));
  expect(files.length).toBeGreaterThan(1);
  for (const file of files) {
    expect(new URL(file).pathname).toMatch(/^\/specknit\//);
    expect((await request.get(file)).status(), file).toBe(200);
  }
});
