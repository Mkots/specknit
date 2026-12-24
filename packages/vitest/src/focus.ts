import type { Extent } from '@mkots/specknit-reporter-core';

/**
 * Whether `.only` left out tests of a file. Vitest reports them as skipped. It
 * keeps `containsOnly` since version 5, but not in its types. Before, only the
 * source can hint at it, so the answer is less certain. Without a skipped test,
 * nothing was left out.
 */
export function readFocus(
  containsOnly: boolean | undefined,
  hasSkipped: boolean,
  source: () => string,
): Extent['scope'] {
  if (!hasSkipped || containsOnly === false) return 'full';
  if (containsOnly) return 'filtered';
  return /\.\s*only\b|\bonly\s*:/.test(source()) ? 'unknown' : 'full';
}
