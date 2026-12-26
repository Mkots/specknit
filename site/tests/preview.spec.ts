import { expect, test } from '@playwright/test';

const home = 'https://mkots.github.io/specknit/';

// [test:site/fr-023#1]
test('a link to a page is shown with a picture', async ({ page, request }) => {
  for (const path of ['./', './docs/', './docs/getting-started/installation/']) {
    await page.goto(path);
    const content = async (selector: string) => {
      const tag = page.locator(`head > meta[${selector}]`);
      await expect(tag, `${selector} in ${path}`).toHaveCount(1);
      return (await tag.getAttribute('content')) ?? '';
    };

    const address = await content('property="og:image"');
    expect(address.startsWith(home), address).toBe(true);
    const response = await request.get(`./${address.slice(home.length)}`);
    expect(response.status(), address).toBe(200);
    expect(response.headers()['content-type']).toBe(await content('property="og:image:type"'));
    // A PNG has its width and height at these places.
    const image = await response.body();
    expect(`${image.readUInt32BE(16)}`).toBe(await content('property="og:image:width"'));
    expect(`${image.readUInt32BE(20)}`).toBe(await content('property="og:image:height"'));

    expect(await content('property="og:image:alt"')).toContain('Verify what your AI agents actually built.');
    expect(await content('name="twitter:card"')).toBe('summary_large_image');
  }
});
