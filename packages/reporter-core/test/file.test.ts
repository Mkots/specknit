import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, test } from 'vitest';
import { below, findProject, findRunId } from '../src/environment.js';
import { extent, message, ReportFile, type Result, type Start } from '../src/index.js';
import { fits, readJson } from './support.js';

let root: string;
beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), 'specknit-'));
  mkdirSync(join(root, '.specify'));
  mkdirSync(join(root, 'packages/cart'), { recursive: true });
});
afterEach(() => rmSync(root, { recursive: true, force: true }));

function start(index = 1, total = 1): Start {
  return {
    runner: 'vitest',
    runnerVersion: '5.0.0',
    reporter: { name: 'x', version: '1.0.0' },
    workspace: join(root, 'packages/cart'),
    shard: { index, total },
  };
}

function passed(file = join(root, 'packages/cart/a.test.ts')): Result {
  return {
    scope: 'full',
    complete: true,
    status: 'passed',
    errors: [],
    tests: [{ id: '1', file, line: 1, column: 1, suite: [], title: 'a', status: 'passed' }],
  };
}

const results = () => join(root, '.specknit/results');
const read = (name = 'cart.json') => readJson(join(results(), name)) as Record<string, unknown>;

// [test:reporters/fr-017#2]
describe('a report file', () => {
  test('replaces the one of the previous run at the start', () => {
    new ReportFile({ sourceId: 'cart' }, start()).finish(passed());
    const file = new ReportFile({ sourceId: 'cart' }, start());
    expect(read()).toMatchObject({ complete: false, status: 'interrupted', scope: 'unknown', tests: [] });
    expect(fits(read())).toBe(true);
    file.finish(passed());
    expect(read()).toMatchObject({
      complete: true,
      root: 'packages/cart',
      runId: findRunId(),
      tests: [{ file: 'a.test.ts' }],
    });
    expect(fits(read())).toBe(true);
    // nothing half written is left, and Git does not see it
    expect(readdirSync(results())).toEqual(['cart.json']);
    expect(readFileSync(join(root, '.specknit/.gitignore'), 'utf8')).toBe('*\n');
  });

  test('has a name of its own for each shard and leaves no older division', () => {
    new ReportFile({ sourceId: 'cart' }, start());
    new ReportFile({ sourceId: 'cart-e2e' }, start());
    for (const index of [1, 2, 3]) new ReportFile({ sourceId: 'cart' }, start(index, 3));
    const shards = [1, 2, 3].map((index) => `cart.${index}-of-3.json`);
    expect(readdirSync(results()).sort()).toEqual(['cart-e2e.json', ...shards].sort());
    new ReportFile({ sourceId: 'cart' }, start(1, 2));
    expect(readdirSync(results()).sort()).toEqual(['cart-e2e.json', 'cart.1-of-2.json'].sort());
  });

  test('with a name of its own leaves no older division either', () => {
    const options = { sourceId: 'cart', output: '.specknit/results/report.json' };
    for (const index of [1, 2]) new ReportFile(options, start(index, 2));
    new ReportFile(options, start());
    expect(readdirSync(results())).toEqual(['report.json']);
  });

  test('can be somewhere else', () => {
    const output = (output: string, shard = start()) => new ReportFile({ sourceId: 'cart', output }, shard).path;
    expect(output('out')).toBe(join(findProject(root), 'out/cart.json'));
    expect(output('out/x.json')).toBe(join(findProject(root), 'out/x.json'));
    expect(output('out/x.json', start(2, 3))).toBe(join(findProject(root), 'out/x.2-of-3.json'));
    expect(existsSync(join(root, '.specknit'))).toBe(false);
  });

  describe('with a link out of the project', () => {
    let outside: string;
    beforeEach(() => {
      outside = realpathSync(mkdtempSync(join(tmpdir(), 'specknit-')));
      mkdirSync(join(outside, 'results'));
      for (const name of ['cart.json', 'cart.1-of-2.json', 'results/cart.json', 'results/cart.1-of-2.json']) {
        writeFileSync(join(outside, name), 'theirs');
      }
    });
    afterEach(() => rmSync(outside, { recursive: true, force: true }));

    const content = () =>
      (readdirSync(outside, { recursive: true }) as string[])
        .filter((name) => name !== 'results')
        .sort()
        .map((name) => [name, readFileSync(join(outside, name), 'utf8')]);

    test('touches nothing there', () => {
      const refused = (link: string, output?: string) => {
        mkdirSync(join(root, link, '..'), { recursive: true });
        symlinkSync(outside, join(root, link));
        const before = content();
        const open = () => new ReportFile({ sourceId: 'cart', output }, start());
        expect(open, link).toThrow(`leads out of the project to ${outside}`);
        expect(content(), link).toEqual(before);
        rmSync(join(root, link));
      };
      refused('.specknit');
      refused('.specknit/results');
      refused('out', 'out');
      refused('out', 'out/results/cart.json');
      refused('out', 'out/new/deeper');
      expect(readdirSync(join(root, '.specknit'))).toEqual([]);
    });

    test('that comes back into the project is refused too', () => {
      mkdirSync(join(root, 'back'));
      rmSync(join(outside, 'results'), { recursive: true });
      symlinkSync(join(root, 'back'), join(outside, 'results'));
      symlinkSync(outside, join(root, '.specknit'));
      expect(() => new ReportFile({ sourceId: 'cart' }, start())).toThrow('leads out of the project');
      expect(existsSync(join(outside, '.gitignore'))).toBe(false);
    });

    test('that leads nowhere creates nothing', () => {
      symlinkSync(join(outside, 'new'), join(root, '.specknit'));
      expect(() => new ReportFile({ sourceId: 'cart' }, start())).toThrow('cannot be followed');
      expect(existsSync(join(outside, 'new'))).toBe(false);
    });

    test('at a file is replaced or left alone, and never followed', () => {
      mkdirSync(results(), { recursive: true });
      symlinkSync(join(outside, 'new'), join(root, '.specknit/.gitignore'));
      symlinkSync(join(outside, 'cart.json'), join(results(), 'cart.json'));
      symlinkSync(join(outside, 'cart.json'), join(results(), `.cart.json.${process.pid}`));
      const before = content();
      new ReportFile({ sourceId: 'cart' }, start()).finish(passed());
      expect(content()).toEqual(before);
      expect(read()).toMatchObject({ complete: true });
    });

    test('is not needed if the output names the place', () => {
      new ReportFile({ sourceId: 'cart', output: join(outside, 'mine') }, start()).finish(passed());
      expect(readJson(join(outside, 'mine/cart.json'))).toMatchObject({ complete: true });
    });
  });

  test('may be behind a link that stays in the project', () => {
    mkdirSync(join(root, 'elsewhere'));
    symlinkSync('elsewhere', join(root, '.specknit'));
    new ReportFile({ sourceId: 'cart' }, start()).finish(passed());
    expect(readdirSync(join(root, 'elsewhere')).sort()).toEqual(['.gitignore', 'results']);
  });

  test('starts at the project if a test is outside of the workspace', () => {
    const file = new ReportFile({ sourceId: 'cart' }, start());
    file.finish(passed(join(root, 'packages/other/b.test.ts')));
    expect(read()).toMatchObject({ root: '.', tests: [{ file: 'packages/other/b.test.ts' }] });
    const outside = passed(join(root, '../b.test.ts'));
    expect(() => file.finish(outside)).toThrow('is not in the project');
  });

  test('cannot be made in vain', () => {
    writeFileSync(join(root, 'file'), '');
    expect(() => new ReportFile({ sourceId: 'cart', output: 'file' }, start())).toThrow();
    for (const sourceId of ['', '../x', '.x', 'a b', undefined as unknown as string]) {
      expect(() => new ReportFile({ sourceId }, start())).toThrow('sourceId');
    }
    rmSync(join(root, '.specify'), { recursive: true });
    expect(() => new ReportFile({ sourceId: 'cart' }, start())).toThrow('.specify/');
  });

});

// [test:fingerprint/fr-003#1]
describe('what was tested', () => {
  const git = (...args: string[]) =>
    execFileSync('git', ['-c', 'user.name=T', '-c', 'user.email=t@example.com', '-c', 'commit.gpgsign=false', ...args], {
      cwd: root,
      encoding: 'utf8',
    }).trim();
  const tested = () => {
    new ReportFile({ sourceId: 'cart' }, start()).finish(passed());
    expect(fits(read()), JSON.stringify(fits.errors)).toBe(true);
    const { commit, workingTree } = read();
    return { commit, workingTree };
  };
  const repository = () => {
    git('init', '--quiet');
    write('a.txt', 'a');
    write('b.txt', 'b');
    write('.gitignore', 'ignored.txt\n');
    git('add', '--all');
    git('commit', '--quiet', '--message', 'a');
  };
  const write = (name: string, text: string) => writeFileSync(join(root, name), text);

  test('is the commit if nothing was changed', () => {
    repository();
    write('ignored.txt', '');
    expect(tested()).toEqual({ commit: git('rev-parse', 'HEAD') });
  });

  test('is each change with the ID of its content', () => {
    repository();
    write('a.txt', 'changed');
    rmSync(join(root, 'b.txt'));
    write('new.txt', 'new');
    write('"quoted"\nname.txt', 'odd');
    symlinkSync('a.txt', join(root, 'link'));
    const id = (text: string) => execFileSync('git', ['hash-object', '--stdin'], { input: text, encoding: 'utf8' }).trim();
    expect(tested()).toEqual({
      workingTree: {
        commit: git('rev-parse', 'HEAD'),
        files: {
          'a.txt': id('changed'),
          'b.txt': null,
          'new.txt': id('new'),
          '"quoted"\nname.txt': id('odd'),
          link: id('a.txt'),
        },
      },
    });
  });

  test('has paths from the root of the project, which can be a part of the repository', () => {
    repository();
    const top = root;
    root = join(root, 'packages');
    mkdirSync(join(root, '.specify'), { recursive: true });
    write('cart/x.ts', 'x');
    try {
      const file = new ReportFile({ sourceId: 'cart' }, { ...start(), workspace: join(root, 'cart') });
      file.finish(passed(join(root, 'cart/a.test.ts')));
      expect(Object.keys((read().workingTree as { files: object }).files)).toEqual(['cart/x.ts']);
    } finally {
      root = top;
    }
  });

  test('is unknown without Git or a commit', () => {
    expect(tested()).toEqual({});
    git('init', '--quiet');
    expect(tested()).toEqual({});
  });
});

test('the run ID joins the jobs of a workflow', () => {
  expect(findRunId({})).toBe('local');
  expect(findRunId({ GITHUB_RUN_ID: '7', GITHUB_RUN_ATTEMPT: '2' })).toBe('github-7');
  expect(findRunId({ CI_PIPELINE_ID: '8' })).toBe('gitlab-8');
  expect(findRunId({ SPECKNIT_RUN_ID: 'mine', GITHUB_RUN_ID: '7' })).toBe('mine');
});

test('a path is relative or not below', () => {
  const real = findProject(root);
  expect(below(real, real)).toBe('.');
  expect(below(real, join(real, 'a/..b'))).toBe('a/..b');
  expect(below(real, join(real, '..b'))).toBe('..b');
  expect(below(real, join(real, '../b'))).toBeUndefined();
});

test('a filter is told before what is unknown', () => {
  expect(extent({ filtered: [], unknown: [] })).toEqual({ scope: 'full' });
  expect(extent({ filtered: [], unknown: ['a', 'b'] })).toEqual({ scope: 'unknown', scopeReason: 'a, b' });
  expect(extent({ filtered: ['c'], unknown: ['a'] })).toEqual({ scope: 'filtered', scopeReason: 'c' });
});

test('a message is plain text', () => {
  expect(message(new Error('\u001b[31mred\u001b[0m '))).toBe('red');
  expect(message({ value: 'thrown' })).toBe('thrown');
  expect(message({ message: 'x'.repeat(3000) })).toHaveLength(2001);
});
