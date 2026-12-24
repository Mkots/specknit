import { describe, expect, test } from 'vitest';
import { examples, fits } from './support.js';

// [test:reporters/fr-001#1]
describe('the schema', () => {
  test.each(examples('valid'))('accepts %s', (_, report) => {
    expect(fits(report), JSON.stringify(fits.errors)).toBe(true);
  });

  test.each(examples('malformed'))('refuses %s', (_, report) => {
    expect(fits(report)).toBe(false);
  });

  // A reader has to refuse them, as tests/reporters.rs checks.
  test.each(examples('contradictory'))('cannot tell that %s is wrong', (_, report) => {
    expect(fits(report), JSON.stringify(fits.errors)).toBe(true);
  });
});
