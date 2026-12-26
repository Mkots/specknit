// A reporter for the test runner of Node.js. The guide "Writing a reporter" explains it.
import { resolve } from 'node:path';
import { message, ReportFile } from '@mkots/specknit-reporter-sdk';

/** Which options of `node --test` leave tests out. */
const FILTERS = ['--test-name-pattern', '--test-skip-pattern', '--test-only'];

/**
 * @param {import('@mkots/specknit-reporter-sdk').ReporterOptions} options
 * @returns a reporter for `--test-reporter`
 */
export function nodeTest(options) {
  // Before the run, so that one that is stopped leaves an incomplete report. The function below only
  // starts with the first event, which can be after a whole file.
  const report = new ReportFile(options, {
    runner: 'node',
    runnerVersion: process.versions.node,
    reporter: { name: 'node-test', version: '1.0.0' },
    workspace: process.cwd(),
    shard: shard(),
  });
  return async function* (events) {
    const tests = [];
    const errors = [];
    // The tests and suites around the current one. Node.js starts them from the outside to the inside.
    const open = [];
    for await (const { type, data } of events) {
      if (type === 'test:start') {
        open.splice(data.nesting, Infinity, data);
        continue;
      }
      if (type !== 'test:pass' && type !== 'test:fail') continue;
      const { error, type: kind } = data.details;
      const around = open.slice(0, data.nesting);
      const outside = { suite: around.map(({ name }) => name), suiteLocations: around.map(position) };
      // The process of a file ends like a test, but is none. A test can have its name, but not its place.
      const isStart = data.nesting === 0 && data.line === 1 && data.column === 1;
      // The whole path is also the name of a hook outside of a suite that fails.
      const isFile = data.name === data.file || (isStart && resolve(data.name) === data.file);
      if (isFile || kind === 'suite') {
        // What failed in a test is told there.
        if (type === 'test:fail' && error?.failureType !== 'subtestsFailed') {
          const suite = [...outside.suite, data.name];
          const suiteLocations = [...outside.suiteLocations, position(data)];
          errors.push({ message: message(error?.cause ?? error), file: data.file, ...(!isFile && { suite, suiteLocations }) });
        }
        continue;
      }
      const status = isSkipped(data) ? 'skipped' : type === 'test:pass' ? 'passed' : 'failed';
      tests.push({
        // The place is no ID: the rows of a loop share it.
        id: String(tests.length),
        file: data.file,
        ...position(data),
        ...outside,
        title: data.name,
        status,
        ...(status === 'skipped' && { expectedStatus: 'skipped' }),
        attempts: status === 'skipped' ? [] : [{ retry: 0, status, durationMs: data.details.duration_ms }],
      });
    }
    const failed = errors.length > 0 || tests.some(({ status }) => status === 'failed');
    report.finish({ ...extent(), complete: true, status: failed ? 'failed' : 'passed', errors, tests });
  };
}

function position({ line, column }) {
  return { line, column };
}

/** A test with `todo` can fail without a consequence, so it proves nothing. */
function isSkipped({ skip, todo }) {
  return (skip ?? false) !== false || (todo ?? false) !== false;
}

function extent() {
  const filter = FILTERS.find((option) => process.execArgv.some((argument) => argument.split('=')[0] === option));
  if (filter) return { scope: 'filtered', scopeReason: filter };
  // Without files, Node.js looks for all tests.
  if (process.argv.length > 1) return { scope: 'unknown', scopeReason: 'files on the command line' };
  return { scope: 'full' };
}

function shard() {
  const option = process.execArgv.find((argument) => argument.startsWith('--test-shard='));
  const [index, total] = (option?.split('=')[1] ?? '1/1').split('/').map(Number);
  return { index, total };
}
