import { expect, test } from 'vitest';
import { readArguments } from '../src/arguments.js';

const read = (...args: string[]) => readArguments(['/bin/playwright', 'test', ...args]);

test.each([
  [[]],
  [['--config', 'e2e.config.ts', '--workers=2', '-j', '3', '--headed']],
  [['--shard=1/3', '--retries', '2', '--reporter', 'dot', '--trace', 'off']],
  [['-u', '-x', '--output', 'out']],
])('%j selects everything', (args) => {
  expect(read(...args)).toEqual({ scope: 'full', list: false });
});

test.each([
  [['a.spec.ts'], 'files a.spec.ts'],
  [['--headed', 'a.spec.ts:7'], 'files a.spec.ts:7'],
  [['-g', 'pays'], '-g'],
  [['-gpays'], '-g'],
  [['--grep=pays', '--workers', '2'], '--grep'],
  [['--project', 'a', 'b', '--headed'], '--project'],
  [['--project=a', 'b.spec.ts'], '--project, files b.spec.ts'],
  [['--last-failed'], '--last-failed'],
  [['--only-changed=main'], '--only-changed'],
  [['--', 'a'], 'files a'],
])('%j filters', (args, scopeReason) => {
  expect(read(...args)).toEqual({ scope: 'filtered', scopeReason, list: false });
});

test('what is not known makes the extent unknown', () => {
  expect(read('--new-option')).toMatchObject({ scope: 'unknown', scopeReason: '--new-option' });
  expect(readArguments(['/bin/other'])).toMatchObject({ scope: 'unknown' });
  expect(read('--list').list).toBe(true);
});
