import { rmSync } from 'node:fs';
import { join } from 'node:path';
import { afterAll, expect, test } from 'vitest';
import { cases, command, Conformance, Project } from '../../reporter-core/test/support.js';

const home = join(import.meta.dirname, 'conformance');
const playwright = command(import.meta.dirname, '@playwright/test', 'cli.js');
afterAll(() => rmSync(home, { recursive: true, force: true }));

const config = `
export default {
  testDir: 'tests',
  fullyParallel: true,
  reporter: [['list'], ['@mkots/specknit-playwright', { sourceId: 'unit' }]],
}
`;

const passes = "test('passes', () => {})";
const runs: Record<string, { source: string; args?: string[] }> = {
  passed: { source: passes },
  failed: { source: `${passes}\ntest('fails', () => { throw new Error('no') })` },
  skipped: { source: `${passes}\ntest.skip('is skipped', () => {})` },
  'expected-failure': { source: "test.fail('fails as declared', () => { throw new Error('no') })" },
  retries: { source: "test('passes when repeated', ({}, info) => { if (info.retry < 1) throw new Error('no') })", args: ['--retries=1'] },
  parameters: { source: "for (const row of [1, 2, 3]) test(`row ${row}`, () => {})" },
  'equal-titles': { source: "test.describe('one', () => { test('has a namesake', () => {}) })\ntest.describe('two', () => { test('has a namesake', () => {}) })" },
  hooks: { source: `${passes}\ntest.afterAll(() => { throw new Error('the hook failed') })` },
  filtered: { source: `${passes}\ntest('is left out', () => {})`, args: ['--grep', 'passes'] },
  'tested-content': { source: passes },
};

// [test:conformance/fr-006-playwright#1]
test('there are reports of real runs for the conformance suite', async () => {
  const kept = new Conformance('playwright');
  const project = (source: string) =>
    new Project(home, { 'playwright.config.ts': config, 'tests/a.spec.ts': `import { test } from '@playwright/test'\n${source}\n` });
  const run = (project: Project, args: string[] = [], env = {}) => project.start(playwright, ['test', ...args], { env }).ended;

  await Promise.all(
    Object.entries(runs).map(async ([name, { source, args }]) => {
      const started = project(source);
      await run(started, args);
      kept.keep(name, started);
    }),
  );

  const slow = project("import { writeFileSync } from 'node:fs'\ntest('never ends', () => {\n  writeFileSync('running', '')\n  return new Promise(() => {})\n})");
  const started = slow.start(playwright, ['test', '--timeout=0']);
  await slow.reached('running', started);
  started.child.kill('SIGKILL');
  await started.ended;
  kept.keep('interrupted', slow);

  const sharded = project("test('first', () => {})");
  sharded.write({ 'tests/b.spec.ts': "import { test } from '@playwright/test'\ntest('second', () => {})" });
  for (const index of [1, 2]) await run(sharded, [`--shard=${index}/2`]);
  kept.keep('shards', sharded);

  const twice = project(passes);
  for (const id of ['1', '2']) {
    await run(twice, [], { SPECKNIT_RUN_ID: id });
    kept.keep('mixed-runs', twice, `${id}-`);
  }
  expect(kept.cases()).toEqual(cases);
});
