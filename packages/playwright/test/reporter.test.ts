import { rmSync } from 'node:fs';
import { join } from 'node:path';
import { afterAll, describe, test } from 'vitest';
import { command, outline, Project } from '../../reporter-core/test/support.js';

const home = import.meta.dirname;
const playwright = command(home, '@playwright/test', 'cli.js');
afterAll(() => rmSync(join(home, '.projects'), { recursive: true, force: true }));

const config = (settings = '', options = "sourceId: 'unit'") => `
export default {
  testDir: 'tests',
  reporter: [['list'], ['@mkots/specknit-playwright', { ${options} }]],
  ${settings}
}
`;

const files = {
  'playwright.config.ts': config(),
  'tests/a.spec.ts': `import { expect, test } from '@playwright/test'
test('passes', () => {})
test.fail('has to fail', () => { expect(1).toBe(2) })
test.skip('is skipped', () => {})
for (const name of ['one', 'two']) test(\`loop \${name}\`, () => {})
test.describe('suite', () => {
  test('inside', () => {})
})
`,
};

function run(project: Project, ...args: string[]) {
  return project.start(playwright, ['test', ...args]).ended;
}

// [test:reporters/fr-016#1]
describe.concurrent('the report of Playwright', () => {
  test('has every case with its place', async ({ expect }) => {
    const project = new Project(home, files);
    const { code, output } = await run(project);
    expect(code, output).toBe(0);
    const report = project.report();
    expect(report).toMatchObject({ runner: 'playwright', scope: 'full', complete: true, status: 'passed', errors: [], root: '.' });
    expect(outline(report)).toEqual([
      'tests/a.spec.ts:2:1 passes: passed',
      'tests/a.spec.ts:3:6 has to fail: failed',
      'tests/a.spec.ts:4:6 is skipped: skipped',
      'tests/a.spec.ts:5:36 loop one: passed',
      'tests/a.spec.ts:5:36 loop two: passed',
      'tests/a.spec.ts:7:3 suite > inside: passed',
    ]);
    expect(report.tests[1]!.expectedStatus).toBe('failed');
    expect(report.tests[5]!.suiteLocations).toEqual([{ line: 6, column: 6 }]);
    // the other reporter still works
    expect(output).toContain('5 passed');
  });

  test('has each attempt, repetition and project', async ({ expect }) => {
    const project = new Project(home, {
      'playwright.config.ts': config("retries: 1, repeatEach: 2, projects: [{ name: 'desktop' }, { name: 'phone' }]"),
      'tests/a.spec.ts': `import { expect, test } from '@playwright/test'
test('is flaky', ({}, info) => { expect(info.retry).toBe(info.project.name === 'phone' ? 1 : 0) })
`,
    });
    const { code, output } = await run(project);
    expect(code, output).toBe(0);
    const report = project.report();
    expect(report.projects).toEqual(['desktop', 'phone']);
    expect(new Set(report.tests.map(({ id }) => id)).size).toBe(4);
    const attempts = report.tests.map(({ project, repeat = 0, attempts }) => [
      project,
      repeat,
      ...attempts!.map(({ status }) => status),
    ]);
    expect(attempts.sort()).toEqual([
      ['desktop', 0, 'passed'],
      ['desktop', 1, 'passed'],
      ['phone', 0, 'failed', 'passed'],
      ['phone', 1, 'failed', 'passed'],
    ]);
  });

  test('has the tests that never started', async ({ expect }) => {
    const project = new Project(home, {
      'playwright.config.ts': config('workers: 1'),
      'tests/a.spec.ts': `import { test } from '@playwright/test'
test.describe.serial('serial', () => {
  test('fails', () => { throw new Error('no') })
  test('second', () => {})
})
`,
      'tests/b.spec.ts': "import { test } from '@playwright/test'\ntest('later', () => {})",
    });
    const { code } = await run(project, '-x');
    expect(code).toBe(1);
    const report = project.report();
    expect(report.status).toBe('failed');
    expect(outline(report).map((line) => line.replace(/^\S+ /, ''))).toEqual([
      'serial > fails: failed',
      'serial > second: not-run',
      'later: not-run',
    ]);
  });

  test('tells what filtered it', async ({ expect }) => {
    const project = new Project(home, files);
    await run(project, '--grep', 'passes');
    expect(project.report()).toMatchObject({ scope: 'filtered', scopeReason: '--grep' });
    project.write({ 'tests/a.spec.ts': files['tests/a.spec.ts'].replace("test('passes'", "test.only('passes'") });
    await run(project);
    const report = project.report();
    expect(report).toMatchObject({ scope: 'filtered', scopeReason: 'test.only' });
    expect(report.tests).toHaveLength(1);
  });

  test('has errors outside of tests', async ({ expect }) => {
    const project = new Project(home, {
      'playwright.config.ts': config(),
      'tests/a.spec.ts': `import { test } from '@playwright/test'
test('passes', () => {})
test('is last', () => {})
test.afterAll(() => { throw new Error('the hook failed') })
`,
    });
    await run(project);
    let report = project.report();
    expect(report.status).toBe('failed');
    expect(report.errors).toHaveLength(1);
    expect(report.errors[0]).toMatchObject({ file: 'tests/a.spec.ts' });
    expect(report.errors[0]!.message).toContain('the hook failed');

    project.write({ 'tests/b.spec.ts': "throw new Error('cannot be loaded')" });
    await run(project);
    report = project.report();
    expect(report.status).toBe('failed');
    expect(report.errors[0]!.message).toContain('cannot be loaded');
  });

  test('has one part for each shard', async ({ expect }) => {
    const project = new Project(home, {
      ...files,
      'playwright.config.ts': config('fullyParallel: true'),
    });
    for (const index of [1, 2]) await run(project, `--shard=${index}/2`);
    expect(project.reports()).toEqual(['unit.1-of-2.json', 'unit.2-of-2.json']);
    const parts = [1, 2].map((index) => project.report(`unit.${index}-of-2`));
    expect(parts.map(({ scope }) => scope)).toEqual(['full', 'full']);
    expect(parts.flatMap(({ tests }) => tests)).toHaveLength(6);
  });

  const slow = {
    ...files,
    'tests/slow.spec.ts': `import { writeFileSync } from 'node:fs'
import { test } from '@playwright/test'
test('never ends', () => {
  writeFileSync('running', '')
  return new Promise(() => {})
})
`,
  };

  test('is incomplete if the time ran out', async ({ expect }) => {
    const project = new Project(home, { ...slow, 'playwright.config.ts': config('globalTimeout: 3000') });
    const { code } = await run(project);
    expect(code).toBe(1);
    expect(project.report()).toMatchObject({ complete: false, status: 'timed-out' });
  });

  test('is incomplete after a signal', async ({ expect }) => {
    for (const signal of ['SIGINT', 'SIGKILL'] as const) {
      const project = new Project(home, slow);
      const started = project.start(playwright, ['test', '--timeout=0']);
      await project.reached('running', started);
      started.child.kill(signal);
      await started.ended;
      expect(project.report(), signal).toMatchObject({ complete: false, status: 'interrupted' });
    }
  });

  test('is not touched by a list of the tests', async ({ expect }) => {
    const project = new Project(home, files);
    const { code, output } = await run(project, '--list');
    expect(code, output).toBe(0);
    expect(output).toContain('Total: 6 tests');
    expect(project.reports()).toEqual([]);
  });

  test('fails the run if it cannot be written', async ({ expect }) => {
    for (const options of ["sourceId: 'unit', output: 'package.json/x'", '']) {
      const project = new Project(home, { ...files, 'playwright.config.ts': config('', options) });
      const { code, output } = await run(project);
      expect(code, output).toBe(1);
      expect(output).toContain('specknit: cannot write the report');
    }
  });
});
