import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import { address, describe, markUnreleased } from '../src/docs/source';
import { titles } from '../src/docs/titles';

const root = join(import.meta.dirname, '../..');
const files = readdirSync(join(root, 'docs'), { recursive: true, encoding: 'utf8' }).filter((name) => name.endsWith('.md'));
const pages = files.map((file) => ({ file, path: `${address(file)}/`, source: readFileSync(join(root, 'docs', file), 'utf8') }));
const heading = (source: string) => source.split('\n')[0]?.replace('# ', '') ?? '';

const navigation = (page: Page) => page.getByRole('navigation', { name: 'Main' });

// [test:documentation/fr-001#1]
test('every file is a page with its heading, and in the navigation once', async ({ page }) => {
  expect(pages.length).toBeGreaterThan(25);
  await page.goto('./docs/');
  const listed = await navigation(page).locator('a[href^="/specknit/"]').evaluateAll((all) => all.map((a) => (a as HTMLAnchorElement).pathname));
  expect(listed.sort()).toEqual(pages.map(({ path }) => `/specknit/${path}`).sort());

  for (const { path, source } of pages) {
    await page.goto(path);
    await expect(page.getByRole('heading', { level: 1 }), path).toHaveText(heading(source));
    await expect(navigation(page).locator('[aria-current=page]'), path).toHaveCount(1);
  }
});

// [test:documentation/fr-002-page#1]
test('links lead to pages, and to files on GitHub', async ({ page }) => {
  const anchors = new Map<string, Set<string>>();
  const links: { from: string; to: string }[] = [];
  for (const { path } of [...pages, { path: '' }]) {
    await page.goto(`./${path}`);
    const here = new URL(page.url()).pathname;
    anchors.set(here, new Set(await page.locator('[id]').evaluateAll((all) => all.map((element) => element.id))));
    const targets = await page.locator('main a[href]').evaluateAll((all) => all.map((a) => (a as HTMLAnchorElement).href));
    links.push(...targets.map((to) => ({ from: here, to })));
  }

  const origin = new URL(page.url()).origin;
  let [inside, outside] = [0, 0];
  for (const { from, to } of links) {
    const url = new URL(to);
    // The video is no page. The test for `every link leads somewhere` asks for it.
    if (url.pathname === '/specknit/demo.mp4') continue;
    if (url.origin === origin) {
      const ids = anchors.get(url.pathname);
      expect(ids, `${to} in ${from}`).toBeDefined();
      if (url.hash) expect([...(ids ?? [])], `${to} in ${from}`).toContain(decodeURIComponent(url.hash.slice(1)));
      inside += 1;
      continue;
    }
    expect(url.protocol, `${to} in ${from}`).toBe('https:');
    const file = /^https:\/\/github\.com\/Mkots\/specknit\/(?:blob|tree)\/main\/([^#]+)/.exec(to)?.[1];
    if (!file) continue;
    expect(existsSync(join(root, file)), `${to} in ${from}`).toBe(true);
    outside += 1;
  }
  expect(inside).toBeGreaterThan(100);
  expect(outside).toBeGreaterThan(pages.length);
});

// [test:documentation/fr-006#1]
test('says which release a page is about, and what is not released', async ({ page }) => {
  const release = /^version = "(.+)"$/m.exec(readFileSync(join(root, 'Cargo.toml'), 'utf8'))?.[1] ?? '';
  for (const { path, source } of pages) {
    await page.goto(path);
    await expect(page.getByText(`For specknit ${release}.`), path).toBeVisible();
    const unreleased = markUnreleased(source, release).match(/^\*Not released yet/gm) ?? [];
    await expect(page.getByText(/^Not released yet: on main, and in /), path).toHaveCount(unreleased.length);
  }
  const part = (version: string) => `Text.\n\n*Since ${version}.*\n\nMore.`;
  expect(markUnreleased(part('0.10.0'), '0.9.1')).toContain('*Not released yet: on `main`, and in 0.10.0.*');
  expect(markUnreleased(part('0.9.1'), '0.9.1')).toBe(part('0.9.1'));
  expect(markUnreleased(part('0.8.0'), '0.10.0')).toBe(part('0.8.0'));
});

// [test:documentation/fr-007#1]
test.describe('searching', () => {
  test('finds the page of a command', async ({ page }) => {
    await page.goto('./docs/');
    await page.getByRole('button', { name: 'Search' }).click();
    await page.getByRole('dialog').getByRole('textbox').fill('specknit untraced');
    const result = page.getByRole('dialog').getByRole('link', { name: 'Files without a requirement' }).first();
    await expect(result).toBeVisible();
    await result.click();
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Files without a requirement');
  });

  test('with a search engine, too', async ({ page, request }) => {
    const sitemap = await (await request.get('./sitemap-0.xml')).text();
    const seen = { titles: new Set<string>(), descriptions: new Set<string>() };
    for (const { path } of pages) {
      await page.goto(path);
      const canonical = `https://mkots.github.io/specknit/${path}`;
      await expect(page.locator('link[rel=canonical]')).toHaveAttribute('href', canonical);
      await expect(page.locator('meta[name=robots]')).toHaveCount(0);
      expect(sitemap).toContain(`<loc>${canonical}</loc>`);
      const description = (await page.locator('meta[name=description]').getAttribute('content')) ?? '';
      expect(description.length, path).toBeGreaterThan(30);
      seen.titles.add(await page.title());
      seen.descriptions.add(description);
    }
    expect(seen.titles.size).toBe(pages.length);
    expect(seen.descriptions.size).toBe(pages.length);
  });
});

// [test:documentation/fr-010#1]
test('a result of a search engine says what the page is about', async ({ page }) => {
  expect(files).toEqual(expect.arrayContaining(Object.keys(titles)));
  for (const { file, path, source } of pages) {
    await page.goto(path);
    const title = titles[file] ?? heading(source);
    await expect(page, path).toHaveTitle(`${title} | specknit`);
    await expect(page.locator('meta[property="og:title"]'), path).toHaveAttribute('content', title);
    // One word, such as "Modes", says too little. The first page and the list of commands are what their heading says.
    if (!['README.md', 'reference/commands.md'].includes(file)) expect(title.split(' ').length, path).toBeGreaterThan(2);
  }
});

// [test:documentation/fr-010-description#1]
test('the description has as many whole sentences as a search engine shows', async () => {
  const sentence = (length: number) => `S${'x'.repeat(length - 2)}.`;
  expect(describe('One `command`. specknit has [two](two.md): Look:')).toBe('One command. specknit has two: Look.');
  expect(describe(`${sentence(80)} ${sentence(79)}`)).toHaveLength(160);
  expect(describe(`${sentence(80)} ${sentence(80)} Short.`)).toBe(sentence(80));
  // The first sentence is never cut.
  expect(describe(`${sentence(200)} Short.`)).toBe(sentence(200));
});

// [test:documentation/fr-008#1]
test.describe('everyone', () => {
  test('is served without other hosts and cookies', async ({ page, context, baseURL }) => {
    const hosts = new Set<string>();
    page.on('request', (request) => {
      if (/^https?:/.test(request.url())) hosts.add(new URL(request.url()).host);
    });
    for (const { path } of pages) await page.goto(path);
    await page.getByRole('button', { name: 'Search' }).click();
    await page.getByRole('dialog').getByRole('textbox').fill('gate');
    await expect(page.getByRole('dialog').getByRole('link').first()).toBeVisible();
    expect([...hosts]).toEqual([new URL(baseURL ?? '').host]);
    expect(await context.cookies()).toEqual([]);
  });

  // A test for each page, as axe takes long and they can run at the same time.
  for (const { path } of pages) {
    test(`can read ${path} with assistive technology`, async ({ page }) => {
      await page.goto(path);
      // A script lets the keyboard scroll long lines of code, once the browser has time.
      await page.waitForFunction(() => [...document.querySelectorAll('pre')].every((pre) => pre.scrollWidth <= pre.clientWidth || pre.tabIndex === 0));
      const { violations } = await new AxeBuilder({ page })
        .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22a', 'wcag22aa'])
        .analyze();
      expect(violations.map((v) => [path, v.id, v.nodes.map((n) => n.html)])).toEqual([]);
    });
  }

  test('can read the pages on a small screen', async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 740 });
    for (const { path } of pages) {
      await page.goto(path);
      const wider = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
      expect(wider, path).toBe(0);
    }
  });

  test.describe('without JavaScript', () => {
    test.use({ javaScriptEnabled: false });

    test('can read the pages and reach them', async ({ page }) => {
      await page.goto('./docs/');
      await navigation(page).getByRole('link', { name: 'One gate' }).click();
      await expect(page.getByRole('heading', { level: 1 })).toHaveText('One gate');
      await expect(page.getByText('It runs no tests, records nothing and changes no file.')).toBeVisible();
      // On a phone, the menu needs a script. The links to the next page and to the previous one do not.
      await page.setViewportSize({ width: 360, height: 740 });
      await page.goto('./docs/');
      for (let visited = 1; visited < pages.length; visited += 1) await page.getByRole('link', { name: /^Next/ }).click();
      await expect(page.getByRole('link', { name: /^Next/ })).toHaveCount(0);
    });
  });
});
