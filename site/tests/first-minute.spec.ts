import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test, type Page } from '@playwright/test';

const root = join(import.meta.dirname, '../..');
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

// [test:site/fr-001#3]
test('the first screen says what the visitor gains and how to install it', async ({ page }) => {
  for (const viewport of [
    { width: 360, height: 740 },
    { width: 1280, height: 720 },
  ]) {
    await page.setViewportSize(viewport);
    await page.goto('./');
    const title = page.getByRole('heading', { level: 1, name: 'Verify what your AI agents actually built.' });
    await expect(title).toBeInViewport({ ratio: 1 });
    const category = page.getByText('Requirements verification for AI-assisted development', { exact: true });
    await expect(category).toBeInViewport({ ratio: 1 });
    const sentence = page.getByText('Trace requirements to implementation, validate test evidence');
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
  const hero = page.locator('section', { has: page.getByRole('heading', { level: 1 }) });
  await expect(hero).toContainText('With skills for Claude Code. The checks work without them');
  await expect(hero.getByRole('link', { name: 'See the example' })).toHaveAttribute('href', /\/examples\/turborepo$/);
  await expect(hero.getByRole('link', { name: 'Download an executable' })).toHaveAttribute('href', /\/releases$/);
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
// [test:site/fr-003-page#2]
test('the terminal shows both recorded runs with the change between them, and says that they are abridged', async ({ page }) => {
  await page.goto('./');
  const terminal = page.locator('.terminal');
  await expect(terminal.locator('[data-typed]')).toHaveText(['specknit trace', 'specknit trace']);
  for (const [run, file] of [
    ['linked', 'trace-linked.txt'],
    ['stale', 'trace.txt'],
  ] as const) {
    const recorded = readFileSync(join(import.meta.dirname, '../src/content', file), 'utf8');
    const shown = await terminal.locator(`[data-output=${run}] p`).allTextContents();
    expect(shown).toEqual(recorded.trimEnd().split('\n').map((line) => line.trim()));
  }

  const parts = await terminal
    .locator('[data-output], [data-change]')
    .evaluateAll((all) => all.map((part) => (part as HTMLElement).dataset.output ?? 'change'));
  expect(parts).toEqual(['linked', 'change', 'stale']);
  const change = terminal.locator('[data-change]');
  await expect(change).toContainText('You change a requirement and raise its revision');
  await expect(change.locator('code')).toHaveText('req:greeting/fr-001#1 #2');
  const font = (selector: string) => terminal.locator(selector).first().evaluate((part) => getComputedStyle(part).fontFamily);
  expect(await font('[data-change] p')).not.toBe(await font('[data-output] p'));
  await expect(terminal.locator('figcaption')).toContainText('Real output for the example project, abridged');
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
    // The states of a feature are all there without a script, see states.spec.ts.
    const words = async (of: Page) => {
      await of.locator('.states').evaluate((states) => states.remove());
      return (await of.locator('body').innerText()).split(/\s+/);
    };
    const expected = await words(scripted);
    await scripted.close();

    await page.goto('./');
    expect(await words(page)).toEqual(expected);
    await page.reload();
    await expect(page.getByRole('button')).toHaveCount(0);
    for (const text of await page.locator('main :is(h1, h2, h3), main p:not([role=status]):not(.space), td, li').all()) {
      await expect(text).toBeVisible();
      await expect(text).toHaveCSS('opacity', '1', { timeout: 10_000 });
    }
    await switchRevision(page);
  });
});

// [test:site/fr-018#1]
test('the problems come right after the first screen, each with an answer', async ({ page }) => {
  await page.goto('./');
  await expect(page.locator('main > section').nth(1).locator('h2')).toHaveAttribute('id', 'problems');
  const problems = page.locator('#problems ~ ul > [data-problem]');
  expect(await problems.count()).toBeGreaterThanOrEqual(2);
  for (const problem of await problems.all()) {
    await expect(problem.getByRole('heading')).not.toBeEmpty();
    await expect(problem.locator('.answer')).toContainText(/revision|specknit (trace|gate)/);
  }
});

// [test:site/fr-019#1]
test.describe('the way to the first trace', () => {
  test('comes before the explanation, and names commands and skills that exist', async ({ page }) => {
    await page.goto('./');
    const headings = await page.locator('main h2').evaluateAll((all) => all.map((heading) => heading.id));
    expect(headings.indexOf('start')).toBeGreaterThan(-1);
    expect(headings.indexOf('start')).toBeLessThan(headings.indexOf('how'));

    const own = page.locator('[data-way=own]');
    await expect(own.locator('pre')).toHaveText(`${command}\ncd your-repo\nspecknit init --minimal`);
    // The order in which each skill finds what the one before it has written.
    const skills = await own.locator('ol code').allTextContents();
    expect(skills).toEqual(['/specknit-specify', '/specknit-plan', '/specknit-tasks', '/specknit-implement']);
    for (const skill of skills) expect(existsSync(join(root, 'assets/skills', skill.slice(1), 'SKILL.md')), skill).toBe(true);
    await expect(own).toContainText('Finally, specknit trace');
  });

  test('is complete for the example', async ({ page, context }) => {
    await context.grantPermissions(['clipboard-read', 'clipboard-write']);
    await page.goto('./');
    const example = page.locator('[data-way=example]');
    await example.getByRole('button', { name: 'Copy the commands for the example' }).click();
    await expect(example.getByRole('status')).toHaveText('Copied');
    const directory = 'examples/turborepo';
    expect((await page.evaluate(() => navigator.clipboard.readText())).split('\n')).toEqual([
      command,
      'git clone https://github.com/Mkots/specknit',
      `cd specknit/${directory}`,
      'specknit trace',
    ]);
    // What the visitor is asked to change is there.
    const file = 'specs/001-greeting/spec.md';
    await expect(example).toContainText(`change fr-001#1 to fr-001#2 in ${file}`);
    expect(readFileSync(join(root, directory, file), 'utf8')).toContain('fr-001#1`');
  });
});

// [test:site/fr-020#1]
test('says how little it takes to try specknit and to remove it', async ({ page }) => {
  await page.goto('./');
  const barrier = page.locator('section', { has: page.locator('#start') }).locator('[data-barrier]');
  const about = (heading: string) => barrier.filter({ has: page.getByRole('heading', { name: heading }) });
  await expect(about('It stays a normal Git repository')).toContainText('overwrites none of yours');
  await expect(about('You can remove it at any time')).toContainText('runs without specknit');
  await expect(about('Already on Spec Kit?')).toContainText('both tools keep their documents in .specify/');
});

// [test:site/fr-024#1]
test.describe('the video', () => {
  test('is loaded and shown only when the visitor asks for it', async ({ page }) => {
    const loaded: string[] = [];
    page.on('request', (request) => loaded.push(new URL(request.url()).pathname));
    await page.goto('./');
    const demo = page.locator('section', { has: page.locator('#demo') });
    await demo.scrollIntoViewIfNeeded();
    await page.waitForLoadState('networkidle');
    expect(loaded).toContain('/specknit/demo.jpg');
    expect(loaded).not.toContain('/specknit/demo.mp4');
    await expect(demo.locator('video')).toHaveCount(0);

    await demo.getByRole('link', { name: 'Play the video' }).focus();
    await page.keyboard.press('Enter');
    const video = demo.locator('video');
    await expect(video).toBeFocused();
    await expect(video).toHaveAttribute('controls');
    await expect(video).toHaveJSProperty('muted', true);
    await expect(video).toHaveJSProperty('autoplay', true);
    await expect.poll(() => loaded).toContain('/specknit/demo.mp4');
    expect(new URL(page.url()).pathname).toBe('/specknit/');
  });

  test('is described in words, with its length', async ({ page }) => {
    await page.goto('./');
    const demo = page.locator('section', { has: page.locator('#demo') });
    await expect(demo.locator('.intro')).toContainText('names the code and the test that belong to the old requirement');
    await expect(demo.locator('figcaption')).toContainText('35 seconds, without sound');
  });

  test.describe('without JavaScript', () => {
    test.use({ javaScriptEnabled: false });

    test('is a link to the file', async ({ page, request }) => {
      await page.goto('./');
      const target = await page.getByRole('link', { name: 'Play the video' }).getAttribute('href');
      const answer = await request.get(target ?? '');
      expect(answer.status()).toBe(200);
      expect(answer.headers()['content-type']).toBe('video/mp4');
    });
  });
});
