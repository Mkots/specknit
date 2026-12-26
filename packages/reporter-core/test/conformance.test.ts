import { rmSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { afterAll, expect, test } from 'vitest';
import { cases, Conformance, Project } from './support.js';

const home = join(import.meta.dirname, 'conformance');
afterAll(() => rmSync(home, { recursive: true, force: true }));

const reporter = `
import { nodeTest } from '${pathToFileURL(join(import.meta.dirname, '../examples/node-test.mjs'))}'
export default nodeTest({ sourceId: 'unit' })
`;
const args = ['--test', '--test-reporter=./reporter.mjs'];

const passes = "test('passes', () => {})";
const runs: Record<string, { source: string; options?: string[] }> = {
  passed: { source: passes },
  failed: { source: `${passes}\ntest('fails', () => { throw new Error('no') })` },
  skipped: { source: `${passes}\ntest('is skipped', { skip: true }, () => {})` },
  parameters: { source: "for (const row of [1, 2, 3]) test(`row ${row}`, () => {})" },
  'equal-titles': { source: "test('has a namesake', () => {})\ntest('has a namesake', () => {})" },
  hooks: { source: `${passes}\nafter(() => { throw new Error('the hook failed') })` },
  filtered: { source: `${passes}\ntest('is left out', () => {})`, options: ['--test-name-pattern=passes'] },
  'tested-content': { source: passes },
};

// [test:conformance/fr-008#1]
test('the example of the guide has reports of real runs for the conformance suite', async () => {
  const kept = new Conformance('node-test');
  const project = (source: string) =>
    new Project(home, { 'reporter.mjs': reporter, 'a.test.mjs': `import { after, test } from 'node:test'\n${source}\n` });
  const start = (project: Project, options: string[] = [], env = {}) => project.start([...args, ...options], { env });
  const run = (...of: Parameters<typeof start>) => start(...of).ended;

  await Promise.all(
    Object.entries(runs).map(async ([name, { source, options }]) => {
      const started = project(source);
      await run(started, options);
      kept.keep(name, started);
    }),
  );

  const slow = project("import { writeFileSync } from 'node:fs'\ntest('never ends', () => {\n  writeFileSync('running', '')\n  return new Promise((resolve) => setTimeout(resolve, 100_000))\n})");
  const started = start(slow);
  await slow.reached('running', started);
  started.child.kill('SIGKILL');
  await started.ended;
  kept.keep('interrupted', slow);

  const sharded = project("test('first', () => {})");
  sharded.write({ 'b.test.mjs': "import { test } from 'node:test'\ntest('second', () => {})" });
  for (const index of [1, 2]) await run(sharded, [`--test-shard=${index}/2`]);
  kept.keep('shards', sharded);

  const twice = project(passes);
  for (const id of ['1', '2']) {
    await run(twice, [], { SPECKNIT_RUN_ID: id });
    kept.keep('mixed-runs', twice, `${id}-`);
  }
  const missing = { 'expected-failure': 'the runner has none', retries: 'the runner has none' };
  kept.leaveOut(missing);
  expect(kept.cases()).toEqual(cases.filter((name) => !(name in missing)));
});

test('the example tells a test from the file that has its name', async () => {
  const project = new Project(home, {
    'reporter.mjs': reporter,
    'a.test.mjs': "import { test } from 'node:test'\ntest('a.test.mjs', () => {})",
    'more/broken.test.mjs': "throw new Error('no')",
  });
  await project.start(args).ended;
  const { tests, errors } = project.report();
  expect(tests.map(({ title }) => title)).toEqual(['a.test.mjs']);
  expect(errors.map(({ suite }) => suite)).toEqual([undefined]);
});
