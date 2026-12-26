import AxeBuilder from '@axe-core/playwright';
import type { Page } from '@playwright/test';

/** How far the page scrolls sideways, and the elements that are cut off. */
export async function cutOff(page: Page): Promise<{ page: number; elements: string[] }> {
  return page.evaluate(() => {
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
}

/** What axe finds against WCAG 2.2 level A and AA. */
export async function violations(page: Page): Promise<unknown[]> {
  const found = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22a', 'wcag22aa'])
    .analyze();
  return found.violations.map((v) => [v.id, v.nodes.map((n) => n.html)]);
}
