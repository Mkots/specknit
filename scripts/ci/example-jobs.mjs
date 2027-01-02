#!/usr/bin/env node
// Do what the workflow of examples/turborepo does for a pull request, with a clean
// checkout for each of its jobs: plan, run the units, bring the reports together, and
// ask the gate. Then compare it with a full run, and try to get a pass that is none.
// Changes nothing in this checkout. Needs `specknit` in the PATH, and Google Chrome.
// Usage: scripts/ci/example-jobs.mjs
import { spawnSync } from 'node:child_process';
import {
  appendFileSync,
  constants,
  copyFileSync,
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

const REPOSITORY = fileURLToPath(new URL('../../', import.meta.url));
const EXAMPLE = 'examples/turborepo';
const RESULTS = '.specknit/results';
const ALL = ['example-web-test-contract', 'example-web-test-unit', 'example-e2e-test-e2e', 'example-greeting-test-unit'];

const CHANGES = [
  {
    name: 'isolated: one requirement',
    file: 'specs/002-escaping/spec.md',
    edit: (text) => text.replace('not interpret it.', 'not interpret it. Quotes count as markup.'),
    scope: 'affected',
    units: ALL.slice(0, 2),
    evaluated: ['req:escaping/fr-001#1'],
  },
  {
    name: 'shared: the package that all others use',
    file: 'packages/greeting/src/index.ts',
    edit: (text) => `${text}\nexport const shared = true;\n`,
    scope: 'affected',
    units: ALL,
    evaluated: ['req:escaping/fr-001#1', 'req:greeting/fr-001#1', 'req:greeting/fr-002#1'],
  },
  {
    name: 'without bounds: the lock file',
    file: 'pnpm-lock.yaml',
    edit: (text) => `${text}\n`,
    scope: 'full',
    units: ALL,
    evaluated: ['req:escaping/fr-001#1', 'req:greeting/fr-001#1', 'req:greeting/fr-002#1'],
  },
  {
    name: 'a document',
    file: 'README.md',
    edit: (text) => `${text}\nMore.\n`,
    scope: 'no_impact',
    units: [],
    evaluated: [],
  },
];

const home = mkdtempSync(join(tmpdir(), 'specknit-jobs-'));
process.on('exit', () => rmSync(home, { recursive: true, force: true }));

function run(cwd, [program, ...args], { env = {}, expect = [0] } = {}) {
  // Nothing of the step that this runs in, such as its outputs.
  const { GITHUB_OUTPUT: _, GITHUB_STEP_SUMMARY: __, ...inherited } = process.env;
  const options = { cwd, encoding: 'utf8', maxBuffer: 2 ** 28, env: { ...inherited, ...env } };
  const { error, status, stdout, stderr } = spawnSync(program, args, options);
  if (error) throw error;
  if (!expect.includes(status)) {
    throw new Error(`${[program, ...args].join(' ')} ended with ${status}\n${stdout}\n${stderr}`);
  }
  return stdout;
}

const git = (cwd, ...args) =>
  run(cwd, ['git', '-c', 'user.name=CI', '-c', 'user.email=ci@example.com', ...args]).trim();

function same(found, expected, what) {
  const [a, b] = [found, expected].map((value) => JSON.stringify(value));
  if (a !== b) throw new Error(`${what}: ${a} instead of ${b}`);
}

function timed(action) {
  const start = performance.now();
  return [action(), (performance.now() - start) / 1000];
}

/** What a job of its own begins with. */
let checkouts = 0;
function checkout(commit, { install = true } = {}) {
  checkouts += 1;
  const dir = join(home, `job-${checkouts}`);
  git(home, 'clone', '--quiet', '--no-checkout', origin, dir);
  git(dir, 'checkout', '--quiet', commit);
  const project = join(dir, EXAMPLE);
  if (install) run(project, ['pnpm', 'install', '--frozen-lockfile']);
  return project;
}

function gate(project, options, expect) {
  return JSON.parse(run(project, ['specknit', '--profile', 'ci', 'gate', '--json', '--no-github-actions', ...options], { expect }));
}

/** The gate in a clean checkout, with these reports. Returns its report. */
function judge(commit, base, reports, expect) {
  const project = checkout(commit, { install: false });
  if (existsSync(reports)) cpSync(reports, join(project, RESULTS), { recursive: true });
  return gate(project, ['--base', base], expect);
}

// The example as it is here, with what example-reporters.sh changed.
const origin = join(home, 'origin');
git(home, 'clone', '--quiet', REPOSITORY, origin);
rmSync(join(origin, EXAMPLE), { recursive: true });
const files = run(REPOSITORY, ['git', 'ls-files', '-z', '--cached', '--others', '--exclude-standard', EXAMPLE]);
for (const file of new Set(files.split('\0').filter((file) => file && existsSync(join(REPOSITORY, file))))) {
  cpSync(join(REPOSITORY, file), join(origin, file));
}
git(origin, 'add', '--all');
// Then the lock file has paths to the packed reporters, which Git ignores.
const reporters = 'dist/reporters';
if (existsSync(join(REPOSITORY, reporters))) {
  cpSync(join(REPOSITORY, reporters), join(origin, reporters), { recursive: true });
  git(origin, 'add', '--force', reporters);
}
git(origin, 'commit', '--quiet', '--allow-empty', '--message', 'The example');
const base = git(origin, 'rev-parse', 'HEAD');

const rows = [];
const kept = [];
for (const [index, change] of CHANGES.entries()) {
  const env = { SPECKNIT_RUN_ID: `jobs-${index}` };
  // Only what a branch has is in a clone.
  git(origin, 'checkout', '--quiet', '-B', `change-${index}`, base);
  const file = join(origin, EXAMPLE, change.file);
  writeFileSync(file, change.edit(readFileSync(file, 'utf8')));
  git(origin, 'commit', '--quiet', '--all', '--message', change.name);
  const head = git(origin, 'rev-parse', 'HEAD');

  const outputs = join(home, `outputs-${index}`);
  const [, planning] = timed(() =>
    run(checkout(head, { install: false }), ['node', 'scripts/plan.mjs', base], { env: { GITHUB_OUTPUT: outputs } }),
  );
  const units = JSON.parse(readFileSync(outputs, 'utf8').replace(/^units=/, ''));
  same(units.map(({ id }) => id), change.units, `the units of "${change.name}"`);

  const reports = join(home, `reports-${index}`);
  const times = units.map((unit) => {
    const [project, seconds] = timed(() => {
      const project = checkout(head);
      run(project, ['node', 'scripts/run-unit.mjs'], { env: { ...env, UNIT: JSON.stringify(unit) } });
      return project;
    });
    mkdirSync(reports, { recursive: true });
    for (const name of readdirSync(join(project, RESULTS))) {
      // No two units write the same report.
      copyFileSync(join(project, RESULTS, name), join(reports, name), constants.COPYFILE_EXCL);
    }
    return seconds;
  });
  const [partial, judging] = timed(() => judge(head, base, reports, [0]));
  same(partial.verdict, 'pass', change.name);
  same(partial.requirements.map(({ id }) => id).sort(), change.evaluated, `what "${change.name}" evaluates`);
  const { evaluation, scope } = partial;
  same(evaluation === 'evaluated' ? scope.effective : evaluation, change.scope, `the scope of "${change.name}"`);

  // Everything, in one job
  const [full, everything] = timed(() => {
    const project = checkout(head);
    run(project, ['pnpm', 'test'], { env });
    return gate(project, [], [0]);
  });
  for (const { id, checks, evidence } of partial.requirements) {
    const other = full.requirements.find((requirement) => requirement.id === id);
    same({ checks, evidence }, { checks: other.checks, evidence: other.evidence }, `${id} in a full run`);
  }
  const sum = times.reduce((a, b) => a + b, 0);
  rows.push([
    change.name,
    change.scope,
    `${units.length} of ${ALL.length}`,
    planning,
    planning + Math.max(0, ...times) + judging,
    planning + sum + judging,
    everything,
  ]);
  kept.push({ head, reports });
}

// What must not be green
function refuse(name, head, reports) {
  const { findings } = judge(head, base, reports, [1, 2]);
  const [{ code, message }] = findings;
  if (!/^(reports|tests)\./.test(code)) throw new Error(`${name} is refused because of ${code}`);
  console.log(`refused: ${name}\n  ${code}  ${message}`);
}
const [isolated, shared] = kept;
const attacks = {
  'a job that is missing in the matrix': ['web-contract.json', (dir, name) => rmSync(join(dir, name)), shared.head],
  'a report of an older run': ['web.json', (dir, name) => cpSync(join(isolated.reports, name), join(dir, name)), shared.head],
  'a missing project of the browser': [
    'e2e.json',
    (dir, name) => {
      const report = JSON.parse(readFileSync(join(dir, name), 'utf8'));
      report.tests = report.tests.filter(({ project }) => project !== 'phone');
      writeFileSync(join(dir, name), JSON.stringify(report));
    },
    shared.head,
  ],
};
for (const [name, [file, attack, head]] of Object.entries(attacks)) {
  const reports = join(home, 'attack');
  rmSync(reports, { recursive: true, force: true });
  cpSync(shared.reports, reports, { recursive: true });
  attack(reports, file);
  refuse(name, head, reports);
}
// Another commit than the one that was planned and tested
git(origin, 'checkout', '--quiet', '-B', 'later', shared.head);
const file = join(origin, EXAMPLE, 'apps/web/src/index.ts');
writeFileSync(file, `${readFileSync(file, 'utf8')}\nexport const later = true;\n`);
git(origin, 'commit', '--quiet', '--all', '--message', 'After the plan');
refuse('a checkout that changed after the plan', git(origin, 'rev-parse', 'HEAD'), shared.reports);

// The last step of the gate
const passed = (env, expect) => run(join(origin, EXAMPLE), ['node', 'scripts/jobs-passed.mjs'], { env, expect });
passed({ PLAN: 'success', UNITS: '[]', TEST: 'skipped' }, [0]);
passed({ PLAN: 'success', UNITS: '[{}]', TEST: 'success' }, [0]);
passed({ PLAN: 'success', UNITS: '[{}]', TEST: 'failure' }, [1]);
passed({ PLAN: 'success', UNITS: '[{}]', TEST: 'skipped' }, [1]);
passed({ PLAN: 'failure', UNITS: '', TEST: 'skipped' }, [1]);

// Old tests on new code, for real: each of these runs three times.
const WEB = { code: 'apps/web/src/index.ts', test: 'apps/web/src/index.test.ts' };
const ESCAPED = "toContain(\"<h1>Hello, &lt;b&gt;!</h1>\")";
const REPLAYS = [
  {
    name: 'the code is broken, and the test expects that',
    edits: [
      [WEB.code, '/[&<>]/g', '/[&]/g'],
      [WEB.test, ESCAPED, 'toContain("<b>")'],
    ],
    results: ['needs_attention'],
  },
  {
    name: 'a refactoring of both',
    edits: [
      [WEB.code, '/[&<>]/g', '/[<>&]/g'],
      [WEB.test, ESCAPED, 'toMatch(/<h1>Hello, &lt;b&gt;!/)'],
    ],
    results: ['no_difference'],
  },
  {
    name: 'a repair of a test that failed before',
    before: [[WEB.code, '"<": "&lt;"', '"<": "&LT;"']],
    edits: [
      [WEB.code, '"<": "&LT;"', '"<": "&#60;"'],
      [WEB.test, ESCAPED, 'toContain("&#60;b")'],
    ],
    results: ['inconclusive'],
  },
  {
    name: 'a function with another name',
    edits: [
      [WEB.code, 'function page', 'function render'],
      [WEB.test, 'import { page }', 'import { render as page }'],
    ],
    results: [],
    leftOut: 1,
  },
];
for (const [index, { name, before = [], edits, results, leftOut = 0 }] of REPLAYS.entries()) {
  const change = (edits, message) => {
    for (const [path, from, to] of edits) {
      const file = join(origin, EXAMPLE, path);
      const text = readFileSync(file, 'utf8');
      if (!text.includes(from)) throw new Error(`${path} has no ${from}`);
      writeFileSync(file, text.replace(from, to));
    }
    git(origin, 'commit', '--quiet', '--all', '--allow-empty', '--message', message);
    return git(origin, 'rev-parse', 'HEAD');
  };
  git(origin, 'checkout', '--quiet', '-B', `replay-${index}`, base);
  const from = change(before, 'Before');
  const project = checkout(change(edits, name), { install: false });
  const command = ['pnpm', 'exec', 'turbo', 'run', 'test:unit', '--filter=@example/web'];
  const [, seconds] = timed(() => run(project, ['node', 'scripts/replay.mjs', from, ...command]));
  const options = ['replay', 'evaluate', '--base', from, '--results', '.specknit/replay', '--json'];
  const found = JSON.parse(run(project, ['specknit', ...options]));
  // One for each requirement whose code is in the file and whose test changed
  same([...new Set(found.answers.map(({ result }) => result))], results, `old tests on new code: ${name}`);
  same(Math.min(found.left_out.length, 1), leftOut, `what was left out: ${name}`);
  same(run(project, ['git', 'status', '--porcelain']), '', 'what changed in the checkout');
  const reasons = [...found.answers, ...found.left_out].map(({ reason }) => reason);
  console.log(`old tests on new code: ${name}, ${seconds.toFixed(1)} s\n  ${reasons.join('\n  ')}`);
}

const seconds = (value) => (typeof value === 'number' ? `${value.toFixed(1)} s` : value);
const table = [
  ['Change', 'Scope', 'Suites', 'Plan', 'Until the verdict, in parallel', 'All jobs together', 'Everything in one job'],
  Array(7).fill('---'),
  ...rows.map((row) => row.map(seconds)),
];
const text = table.map((row) => `| ${row.join(' | ')} |`).join('\n');
console.log(text);
if (process.env.GITHUB_STEP_SUMMARY) {
  appendFileSync(process.env.GITHUB_STEP_SUMMARY, `## Incremental and full runs of the example\n\n${text}\n`);
}
