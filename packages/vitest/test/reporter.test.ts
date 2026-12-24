import { rmSync } from 'node:fs';
import { join } from 'node:path';
import { afterAll, describe, expect, test } from 'vitest';
import { command, outline, Project } from '../../reporter-core/test/support.js';

const home = import.meta.dirname;
const vitest = command(home, 'vitest', 'vitest.mjs');
afterAll(() => rmSync(join(home, '.projects'), { recursive: true, force: true }));

const config = (test = '', options = "sourceId: 'unit'") => `
import { SpecknitReporter } from '@mkots/specknit-vitest'
export default {
  test: { includeTaskLocation: true, reporters: ['default', new SpecknitReporter({ ${options} })], ${test} },
}
`;

const files = {
  'vitest.config.ts': config(),
  'a.test.ts': `import { afterAll, describe, expect, test } from 'vitest'
let tries = 0
test('passes', () => {})
test('is flaky', { retry: 1 }, () => { expect(++tries).toBe(2) })
test.fails('has to fail', () => { expect(1).toBe(2) })
test.skip('is skipped', () => {})
test.todo('is planned')
describe('suite', () => {
  test.each([1, 2])('row %i', () => {})
})
`,
  'b.test.ts': `import { test } from 'vitest'
test('other', () => {})
`,
};

function run(project: Project, ...args: string[]) {
  return project.start(vitest, ['run', ...args]).ended;
}

// [test:reporters/fr-015#1]
describe.concurrent('the report of Vitest', () => {
  test('has every case with its place and attempts', async ({ expect }) => {
    const project = new Project(home, files);
    const { code, output } = await run(project);
    expect(code, output).toBe(0);
    const report = project.report();
    expect(report).toMatchObject({ runner: 'vitest', scope: 'full', complete: true, status: 'passed', errors: [], root: '.' });
    expect(outline(report).sort()).toEqual([
      'a.test.ts:3:1 passes: passed',
      'a.test.ts:4:1 is flaky: passed',
      'a.test.ts:5:6 has to fail: failed',
      'a.test.ts:6:6 is skipped: skipped',
      'a.test.ts:7:6 is planned: skipped',
      'a.test.ts:9:20 suite > row 1: passed',
      'a.test.ts:9:20 suite > row 2: passed',
      'b.test.ts:2:1 other: passed',
    ]);
    const named = (title: string) => report.tests.find((test) => test.title === title)!;
    expect(named('is flaky').attempts).toMatchObject([{ status: 'failed' }, { status: 'passed' }]);
    expect(named('has to fail').expectedStatus).toBe('failed');
    expect(named('row 1').suiteLocations).toEqual([{ line: 8, column: 1 }]);
    // the other reporter still works
    expect(output).toContain('Test Files');
  });

  test.each([
    ['--testNamePattern', ['-t', 'passes']],
    ['files a.test', ['a.test']],
    ['--project', ['--project', 'one']],
    ['--changed', ['--changed', '--passWithNoTests']],
  ])('tells that %s filtered it', async (reason, args) => {
    const project = new Project(home, { ...files, 'vitest.config.ts': config("name: 'one'") });
    const { output } = await run(project, ...args);
    const { scope, scopeReason } = project.report();
    expect({ scope, scopeReason }, output).toEqual({ scope: 'filtered', scopeReason: reason });
  });

  test('tells that a focus left tests out', async ({ expect }) => {
    const only = files['a.test.ts'].replace("test('passes'", "test.only('passes'");
    const project = new Project(home, { ...files, 'a.test.ts': only });
    const { output } = await run(project);
    const { scope, scopeReason } = project.report();
    expect({ scope, scopeReason }, output).toEqual({ scope: 'filtered', scopeReason: 'test.only' });
  });

  test('keeps projects with the same files apart', async ({ expect }) => {
    const project = new Project(home, {
      'vitest.config.ts': config("projects: ['packages/*']"),
      'packages/one/vitest.config.ts': "export default { test: { name: 'one', includeTaskLocation: true } }",
      'packages/two/vitest.config.ts': "export default { test: { name: 'two', includeTaskLocation: true } }",
      'packages/one/b.test.ts': files['b.test.ts'],
      'packages/two/b.test.ts': files['b.test.ts'].replace('{}', "{ throw new Error('no') }"),
    });
    const { code, output } = await run(project);
    expect(code, output).toBe(1);
    const report = project.report();
    expect(report.projects?.sort()).toEqual(['one', 'two']);
    expect(report.status).toBe('failed');
    expect(outline(report).sort()).toEqual([
      'packages/one/b.test.ts:2:1 [one] other: passed',
      'packages/two/b.test.ts:2:1 [two] other: failed',
    ]);
  });

  test('has errors outside of tests with their scope', async ({ expect }) => {
    const project = new Project(home, {
      ...files,
      'broken.test.ts': "throw new Error('cannot be loaded')",
      'hook.test.ts': `import { afterAll, describe, test } from 'vitest'
describe('suite', () => {
  afterAll(() => { throw new Error('the hook failed') })
  test('passes', () => {})
})
`,
      'late.test.ts': `import { test } from 'vitest'
test('passes', async () => {
  setTimeout(() => { throw new Error('nobody waits') })
  await new Promise((resolve) => setTimeout(resolve, 100))
})
`,
    });
    const { code } = await run(project);
    expect(code).toBe(1);
    const { errors, status } = project.report();
    expect(status).toBe('failed');
    expect(errors).toHaveLength(3);
    expect(errors).toEqual(
      expect.arrayContaining([
        { message: 'cannot be loaded', file: 'broken.test.ts' },
        { message: 'the hook failed', file: 'hook.test.ts', suite: ['suite'], suiteLocations: [{ line: 2, column: 1 }] },
        { message: 'nobody waits' },
      ]),
    );
  });

  test('has one part for each shard', async ({ expect }) => {
    const project = new Project(home, files);
    for (const index of [1, 2]) await run(project, `--shard=${index}/2`);
    expect(project.reports()).toEqual(['unit.1-of-2.json', 'unit.2-of-2.json']);
    const parts = [1, 2].map((index) => project.report(`unit.${index}-of-2`));
    expect(parts.map(({ scope }) => scope)).toEqual(['full', 'full']);
    expect(parts.flatMap(({ tests }) => tests)).toHaveLength(8);
  });

  test('names the setting for positions if they are missing', async ({ expect }) => {
    const project = new Project(home, { ...files, 'vitest.config.ts': config().replace('includeTaskLocation: true,', '') });
    const { output } = await run(project);
    expect(output).toContain('includeTaskLocation: true');
    expect(project.report().tests[0]!.line).toBeUndefined();
  });

  test.each(['SIGINT', 'SIGKILL'] as const)('is incomplete after %s', async (signal) => {
    const project = new Project(home, {
      ...files,
      'slow.test.ts': `import { writeFileSync } from 'node:fs'
import { test } from 'vitest'
test('never ends', { timeout: 100_000 }, () => {
  writeFileSync('running', '')
  return new Promise(() => {})
})
`,
    });
    const started = project.start(vitest, ['run']);
    await project.reached('running', started);
    started.child.kill(signal);
    await started.ended;
    expect(project.report()).toMatchObject({ complete: false, status: 'interrupted' });
  });

  test('is not written in watch mode', async ({ expect }) => {
    const project = new Project(home, {
      ...files,
      'c.test.ts': "import { writeFileSync } from 'node:fs'\nimport { test } from 'vitest'\ntest('c', () => writeFileSync('running', ''))",
    });
    const started = project.start(vitest, ['--watch']);
    await project.reached('running', started);
    await new Promise((resolve) => setTimeout(resolve, 500));
    started.child.kill();
    expect((await started.ended).output).toContain('no report in watch mode');
    expect(project.reports()).toEqual([]);
  });

  test('fails the run if it cannot be written', async ({ expect }) => {
    for (const options of ["sourceId: 'unit', output: 'package.json/x'", "sourceId: ''"]) {
      const project = new Project(home, { ...files, 'vitest.config.ts': config('', options) });
      const { code, output } = await run(project);
      expect(code, output).not.toBe(0);
    }
  });
});
