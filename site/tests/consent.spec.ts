import { expect, test, type BrowserContext, type Page } from '@playwright/test';

const id = 'G-H73ZC6SG47';
const banner = (page: Page) => page.getByRole('region', { name: 'May we count your visit?' });
const change = (page: Page) => page.getByRole('button', { name: 'Change your choice' });

/** Answers for Google, like its tag with a cookie, and collects the requests. */
async function google(context: BrowserContext): Promise<string[]> {
  const requests: string[] = [];
  await context.route(/^https:\/\/www\.googletagmanager\.com\//, (route) => {
    requests.push(route.request().url());
    return route.fulfill({
      contentType: 'text/javascript',
      body: `for (const name of ['_ga', '_ga_H73ZC6SG47']) document.cookie = name + '=1; path=/specknit/';`,
    });
  });
  return requests;
}

/** What the page has told the tag of Google. */
const told = (page: Page) =>
  page.evaluate(() => (window as { dataLayer?: IArguments[] }).dataLayer?.map((entry) => [...entry]) ?? []);

const cookies = async (context: BrowserContext) => (await context.cookies()).map((cookie) => cookie.name).sort();

// [test:site/fr-014#1]
test.describe('the banner', () => {
  test('asks once, and offers both answers alike', async ({ page, context }) => {
    const requests = await google(context);
    await page.goto('./');
    await expect(banner(page)).toContainText('Google Analytics would set cookies');
    await expect(banner(page).getByRole('link', { name: 'Privacy' })).toHaveAttribute('href', '#privacy');

    const looks = await banner(page)
      .getByRole('button')
      .evaluateAll((all) =>
        all.map((button) => {
          const { color, backgroundColor, borderColor, fontSize, fontWeight } = getComputedStyle(button);
          return { color, backgroundColor, borderColor, fontSize, fontWeight, height: button.clientHeight };
        }),
      );
    expect(looks).toHaveLength(2);
    expect(looks[0]).toEqual(looks[1]);

    await banner(page).getByRole('button', { name: 'Decline' }).click();
    await expect(banner(page)).toBeHidden();
    await page.reload();
    await expect(change(page)).toBeVisible();
    await expect(banner(page)).toBeHidden();
    expect(requests).toEqual([]);
  });

  test('comes back when the visitor wants to change the answer', async ({ page, context }) => {
    const requests = await google(context);
    await page.goto('./');
    await banner(page).getByRole('button', { name: 'Decline' }).click();
    await change(page).click();
    await expect(banner(page).getByRole('button', { name: 'Decline' })).toBeFocused();
    await banner(page).getByRole('button', { name: 'Allow' }).click();
    await expect(banner(page)).toBeHidden();
    await expect(change(page)).toBeFocused();
    await expect.poll(() => requests.length).toBe(1);
  });

  test('works if the browser refuses its storage', async ({ page }) => {
    await page.addInitScript(() => {
      Object.defineProperty(window, 'localStorage', {
        get() {
          throw new DOMException('no', 'SecurityError');
        },
      });
    });
    await page.goto('./');
    await banner(page).getByRole('button', { name: 'Decline' }).click();
    await expect(banner(page)).toBeHidden();
  });

  test('is not there without JavaScript', async ({ browser, baseURL }) => {
    const page = await browser.newPage({ javaScriptEnabled: false });
    await page.goto(baseURL ?? '');
    await expect(page.locator('[data-consent]')).toBeHidden();
    await expect(page.locator('[data-consent-change]')).toBeHidden();
    await page.close();
  });
});

// [test:site/fr-015#1]
test.describe('the analytics', () => {
  test('count this visit and the next one after consent, without ads', async ({ page, context }) => {
    const requests = await google(context);
    await page.goto('./');
    await banner(page).getByRole('button', { name: 'Allow' }).click();
    const tag = `https://www.googletagmanager.com/gtag/js?id=${id}`;
    await expect.poll(() => requests).toEqual([tag]);

    const commands = await told(page);
    expect(commands[0]).toEqual([
      'consent',
      'default',
      { analytics_storage: 'granted', ad_storage: 'denied', ad_user_data: 'denied', ad_personalization: 'denied' },
    ]);
    expect(commands.at(-1)).toEqual([
      'config',
      id,
      {
        allow_google_signals: false,
        allow_ad_personalization_signals: false,
        cookie_expires: 15_552_000,
        cookie_path: '/specknit/',
      },
    ]);

    await page.reload();
    await expect.poll(() => requests).toEqual([tag, tag]);
    await expect(banner(page)).toBeHidden();
  });

  test('stop when the consent is withdrawn, and their cookies are gone', async ({ page, context }) => {
    const requests = await google(context);
    await page.goto('./');
    await banner(page).getByRole('button', { name: 'Allow' }).click();
    await expect.poll(() => cookies(context)).toEqual(['_ga', '_ga_H73ZC6SG47']);

    await change(page).click();
    await banner(page).getByRole('button', { name: 'Decline' }).click();
    expect(await cookies(context)).toEqual([]);
    // Google documents this switch for its tag.
    expect(await page.evaluate((name) => (window as unknown as Record<string, unknown>)[name], `ga-disable-${id}`)).toBe(true);

    await page.reload();
    await expect(change(page)).toBeVisible();
    expect(requests).toHaveLength(1);
  });

  test('stop in the other tabs, too', async ({ page, context }) => {
    const requests = await google(context);
    await page.goto('./');
    await banner(page).getByRole('button', { name: 'Allow' }).click();
    const other = await context.newPage();
    await other.goto(page.url());
    await expect.poll(() => requests.length).toBe(2);
    const off = () => other.evaluate((name) => (window as unknown as Record<string, unknown>)[name], `ga-disable-${id}`);
    expect(await off()).toBe(false);

    await change(page).click();
    await banner(page).getByRole('button', { name: 'Decline' }).click();
    await expect.poll(off).toBe(true);
  });
});

// [test:site/fr-016#1]
test('the page describes the data, also without JavaScript', async ({ browser, baseURL }) => {
  const page = await browser.newPage({ javaScriptEnabled: false });
  await page.goto(baseURL ?? '');
  const footer = page.getByRole('contentinfo');
  await expect(footer.getByRole('heading', { name: 'Privacy' })).toHaveAttribute('id', 'privacy');
  await expect(footer).toContainText('Google receives which parts of the page you use, where you came from, and data about your browser');
  await expect(footer).toContainText('cookies for up to six months');
  await expect(footer).toContainText('If you decline, only that choice is stored');
  await expect(footer.getByRole('link', { name: 'How Google uses the data' })).toHaveAttribute('href', /^https:\/\/policies\.google\.com\//);
  await page.close();
});

// [test:site/fr-017#1]
test('the page has the code of Google Search Console', async ({ page }) => {
  await page.goto('./');
  await expect(page.locator('head > meta[name="google-site-verification"]')).toHaveAttribute(
    'content',
    'rFyhQGIGogR5QGnkv9UXyr6Ma3TNOXLlW9d16ybyey8',
  );
});
