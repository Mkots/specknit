import { rmSync } from 'node:fs';
import { join } from 'node:path';
import { afterAll, expect, test } from 'vitest';
import { cases, command, Conformance, Project } from '../../reporter-core/test/support.js';

const home = join(import.meta.dirname, 'conformance');
const vitest = command(import.meta.dirname, 'vitest', 'vitest.mjs');
afterAll(() => rmSync(home, { recursive: true, force: true }));

const config = `
import { SpecknitReporter } from '@mkots/specknit-vitest'
export default {
  test: { includeTaskLocation: true, reporters: ['default', new SpecknitReporter({ sourceId: 'unit' })] },
}
`;

const passes = "test('passes', () => {})";
const runs: Record<string, { source: string; args?: string[] }> = {
  passed: { source: passes },
  failed: { source: `${passes}\ntest('fails', () => { throw new Error('no') })` },
  skipped: { source: `${passes}\ntest.skip('is skipped', () => {})` },
  'expected-failure': { source: "test.fails('fails as declared', () => { throw new Error('no') })" },
  retries: { source: "let tries = 0\ntest('passes when repeated', { retry: 1 }, () => { if (++tries < 2) throw new Error('no') })" },
  parameters: { source: "test.each([1, 2, 3])('row %i', () => {})" },
  'equal-titles': { source: "test('has a namesake', () => {})\ntest('has a namesake', () => {})" },
  hooks: { source: `${passes}\nafterAll(() => { throw new Error('the hook failed') })` },
  filtered: { source: `${passes}\ntest('is left out', () => {})`, args: ['-t', 'passes'] },
  'tested-content': { source: passes },
};

// [test:conformance/fr-006-vitest#1]
test('there are reports of real runs for the conformance suite', async () => {
  const kept = new Conformance('vitest');
  const project = (source: string) =>
    new Project(home, { 'vitest.config.ts': config, 'a.test.ts': `import { afterAll, test } from 'vitest'\n${source}\n` });
  const run = (project: Project, args: string[] = [], env = {}) => project.start(vitest, ['run', ...args], { env }).ended;

  await Promise.all(
    Object.entries(runs).map(async ([name, { source, args }]) => {
      const started = project(source);
      await run(started, args);
      kept.keep(name, started);
    }),
  );

  const slow = project("import { writeFileSync } from 'node:fs'\ntest('never ends', { timeout: 100_000 }, () => {\n  writeFileSync('running', '')\n  return new Promise(() => {})\n})");
  const started = slow.start(vitest, ['run']);
  await slow.reached('running', started);
  started.child.kill('SIGKILL');
  await started.ended;
  kept.keep('interrupted', slow);

  const sharded = project("test('first', () => {})");
  sharded.write({ 'b.test.ts': "import { test } from 'vitest'\ntest('second', () => {})" });
  for (const index of [1, 2]) await run(sharded, [`--shard=${index}/2`]);
  kept.keep('shards', sharded);

  const twice = project(passes);
  for (const id of ['1', '2']) {
    await run(twice, [], { SPECKNIT_RUN_ID: id });
    kept.keep('mixed-runs', twice, `${id}-`);
  }
  expect(kept.cases()).toEqual(cases);
});
