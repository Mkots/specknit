import { expect, test } from 'vitest';
import { readFocus } from '../src/focus.js';

test('Vitest is believed if it tells', () => {
  expect(readFocus(true, true, () => '')).toBe('filtered');
  expect(readFocus(false, true, () => "log('.only')")).toBe('full');
  expect(readFocus(true, false, () => '')).toBe('full');
});

test.each([
  ["test.only('a', f)", 'unknown'],
  ["test\n  .only.each([1])('a', f)", 'unknown'],
  ["test('a', { only: true }, f)", 'unknown'],
  ["test.skip('a', onlyThis)", 'full'],
])('an older version leaves %j to the source', (source, scope) => {
  expect(readFocus(undefined, true, () => source)).toBe(scope);
});
