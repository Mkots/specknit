// Squawk as a test runner: each rule on each file is a test. Squawk tells only what it
// found, so this has to make sure that nothing found means nothing wrong.
import { execFileSync, spawnSync } from 'node:child_process';
import { readdirSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { message, ReportFile } from '@mkots/specknit-reporter-sdk';

const here = dirname(fileURLToPath(import.meta.url));
const project = dirname(here);
const settings = join(here, 'squawk.toml');
const command = createRequire(import.meta.url).resolve('squawk-cli/js/bin/squawk');

const suites = [];
let current;

/** A suite of checks. Put the tag of a requirement in front of it. */
export function describe(title, body) {
  current = { title, ...caller(describe), checks: [] };
  suites.push(current);
  body();
}

/**
 * Check all migrations in `directory` with one rule of Squawk. `violation` is SQL that
 * breaks the rule. If Squawk does not find it there, the rule is off and proves nothing.
 */
export function squawk({ rule, directory, violation }) {
  current.checks.push({ rule, directory, violation, position: caller(squawk) });
}

/** Carry out all checks, write the report and set the exit code. */
export function run({ sourceId }) {
  // First of all, so that a run that is stopped leaves an incomplete report.
  const report = new ReportFile(
    { sourceId, projectRoot: project },
    {
      runner: 'squawk',
      runnerVersion: execFileSync(command, ['--version'], { encoding: 'utf8' }).trim().split(' ').at(-1),
      reporter: { name: 'squawk-checks', version: '1.0.0' },
      workspace: project,
      shard: { index: 1, total: 1 },
    },
  );
  const tests = [];
  const errors = [];
  for (const { title, line, column, file, checks } of suites) {
    const suite = { file, suite: [title], suiteLocations: [{ line, column }] };
    for (const { position, ...check } of checks) {
      try {
        for (const { title, problems } of results(check)) {
          const status = problems.length === 0 ? 'passed' : 'failed';
          tests.push({ id: String(tests.length), ...suite, ...position, title, status, attempts: [{ retry: 0, status }] });
          console.log(`${status === 'passed' ? '✔' : '✘'} ${title}`);
          for (const problem of problems) console.log(`    ${problem}`);
        }
      } catch (error) {
        errors.push({ ...suite, message: message(error) });
        console.error(`✘ ${check.rule}: ${message(error)}`);
      }
    }
  }
  const failed = errors.length > 0 || tests.some(({ status }) => status === 'failed');
  // This runs all checks, and has no option that leaves one out.
  report.finish({ scope: 'full', complete: true, status: failed ? 'failed' : 'passed', errors, tests });
  process.exitCode = failed ? 1 : 0;
}

/** The results of one check: the rule itself, then the rule on each file. */
function* results({ rule, directory, violation }) {
  const isFound = lint('violation.sql', violation).some(({ rule_name }) => rule_name === rule);
  yield { title: `${rule} finds a violation`, problems: isFound ? [] : ['the rule is off, or `violation` does not break it'] };

  const files = readdirSync(join(project, directory), { recursive: true }).filter((file) => file.endsWith('.sql')).sort();
  if (files.length === 0) throw new Error(`there is no migration in ${directory}/`);
  for (const file of files) {
    const path = `${directory}/${file}`;
    // With a syntax error, Squawk may have missed the rest of the file.
    const found = lint(path, readFileSync(join(project, path), 'utf8')).filter(
      ({ rule_name }) => rule_name === rule || rule_name === 'syntax-error',
    );
    yield { title: `${rule}: ${path}`, problems: found.map(({ line, message }) => `${path}:${line + 1} ${message}`) };
  }
}

/** What Squawk finds in `sql`. Throws unless Squawk says that it came to its end. */
function lint(path, sql) {
  // A comment can switch off a rule, and the output of Squawk does not say so.
  const input = sql.replaceAll('squawk-ignore', 'squawk_ignore');
  // The file is given by its content, so that no setting can exclude its path.
  const { error, status, stdout, stderr } = spawnSync(
    command,
    ['--config', settings, '--reporter', 'json', '--stdin-filepath', path],
    { cwd: project, input, encoding: 'utf8' },
  );
  if (error) throw error;
  // 1 also means that Squawk could not run. Then there is no JSON.
  if (status !== 0 && status !== 1) throw new Error(`Squawk failed on ${path}: ${stderr}`);
  try {
    return JSON.parse(stdout);
  } catch {
    throw new Error(`Squawk gave no result for ${path}: ${stderr || stdout}`);
  }
}

/** Where `callee` was called, as specknit finds it in the source. */
function caller(callee) {
  const holder = {};
  Error.captureStackTrace(holder, callee);
  const [, url, line, column] = /(file:\/\/.*?):(\d+):(\d+)\)?$/.exec(holder.stack.split('\n')[1]);
  return { file: fileURLToPath(url), line: Number(line), column: Number(column) };
}
