import { extent, type Extent } from '@mkots/specknit-reporter-core';

/** Options of `playwright test` that choose tests, and how many values follow. */
const FILTERS = {
  '-g': 1,
  '--grep': 1,
  '-G': 1,
  '--grep-invert': 1,
  '--last-failed': 0,
  '--no-deps': 0,
  '--only-changed': 'optional',
  '--project': 'many',
  '--test-list': 1,
  '--test-list-invert': 1,
} as const;

const OTHERS = {
  '--add-reporter': 1,
  '--browser': 1,
  '-c': 1,
  '--config': 1,
  '--debug': 'optional',
  '--fail-on-flaky-tests': 0,
  '--forbid-only': 0,
  '--fully-parallel': 0,
  '--global-timeout': 1,
  '--headed': 0,
  '--ignore-snapshots': 0,
  '-j': 1,
  '--workers': 1,
  '--last-failed-file': 1,
  '--max-failures': 1,
  '--output': 1,
  '--pass-with-no-tests': 0,
  '--quiet': 0,
  '--repeat-each': 1,
  '--reporter': 1,
  '--retries': 1,
  '--shard': 1,
  '--shuffle': 'optional',
  '--timeout': 1,
  '--trace': 1,
  '--tsconfig': 1,
  '-u': 'optional',
  '--update-snapshots': 'optional',
  '--update-source-method': 1,
  '-x': 0,
} as const;

/**
 * Whether a command selects all tests of the configuration. Playwright does not
 * tell a reporter about the others, so an option that is not known here makes
 * the answer unknown. A file after an option with an optional value cannot be
 * told from that value, so it counts as a filter.
 */
export function readArguments(argv: readonly string[]): Extent & { list: boolean } {
  const filtered: string[] = [];
  const unknown: string[] = [];
  const start = argv.indexOf('test');
  if (start < 0) unknown.push('not started with `playwright test`');
  const args = start < 0 ? [] : argv.slice(start + 1);
  let list = false;
  for (let i = 0; i < args.length; i++) {
    const arg = args[i]!;
    if (arg === '--') {
      filtered.push(...args.slice(i + 1).map((file) => `files ${file}`));
      break;
    }
    if (!arg.startsWith('-')) {
      filtered.push(`files ${arg}`);
      continue;
    }
    // `--grep=x`, and `-gx` for the short ones
    const isLong = arg.startsWith('--');
    const option = isLong ? arg.split('=', 1)[0]! : arg.slice(0, 2);
    const isJoined = arg.length > option.length;
    if (option === '--list') {
      list = true;
      continue;
    }
    if (option in FILTERS) filtered.push(option);
    else if (!(option in OTHERS)) unknown.push(option);
    const values = { ...FILTERS, ...OTHERS }[option as keyof typeof FILTERS | keyof typeof OTHERS];
    if (isJoined) continue;
    if (values === 1) i += 1;
    if (values === 'many') while (args[i + 1] && !args[i + 1]!.startsWith('-')) i += 1;
  }
  return { ...extent({ filtered, unknown }), list };
}
