import { dirname } from 'node:path';
import {
  extent,
  message,
  ReportFile,
  type Attempt,
  type Extent,
  type Location,
  type ReporterOptions,
  type RunError,
  type Test,
} from '@mkots/specknit-reporter-core';
import type {
  FullConfig,
  FullResult,
  Reporter,
  Suite,
  TestCase,
  TestError,
  TestResult,
  TestStep,
} from '@playwright/test/reporter';
import manifest from '../package.json' with { type: 'json' };
import { readArguments } from './arguments.js';

export type { ReporterOptions };

// [impl:reporters/fr-016#1]
/** Writes what Playwright selected and executed for `specknit verify`. */
export class SpecknitReporter implements Reporter {
  private config: FullConfig | undefined;
  private suite: Suite | undefined;
  private file: ReportFile | undefined;
  private problem: unknown;
  private readonly errors: RunError[] = [];

  constructor(private readonly options: ReporterOptions) {}

  printsToStdio(): boolean {
    return false;
  }

  onBegin(config: FullConfig, suite: Suite): void {
    this.config = config;
    this.suite = suite;
    if (this.arguments().list) return;
    const { index, total } = getShard(config);
    // Playwright goes on after an error in a reporter, so `onEnd` fails the run.
    try {
      this.file = new ReportFile(this.options, {
        runner: 'playwright',
        runnerVersion: config.version,
        reporter: { name: manifest.name, version: manifest.version },
        workspace: config.configFile ? dirname(config.configFile) : config.rootDir,
        shard: { index, total },
      });
    } catch (error) {
      this.problem = error;
    }
  }

  onError(error: TestError): void {
    const { location } = error;
    const place = location ? `${location.file}:${location.line}: ` : '';
    this.errors.push({ message: place + message(error) });
  }

  async onEnd(result: FullResult): Promise<{ status: 'failed' } | undefined> {
    if (!this.config || !this.suite || this.arguments().list) return undefined;
    try {
      if (this.problem) throw this.problem;
      this.write(result);
      return undefined;
    } catch (error) {
      console.error(`specknit: cannot write the report: ${message(error)}`);
      return { status: 'failed' };
    }
  }

  private write(result: FullResult): void {
    const all = this.suite!.allTests();
    const tests = all.map(readTest);
    const errors = [...this.errors, ...all.flatMap(hookErrors)];
    const status = ({ passed: 'passed', failed: 'failed', timedout: 'timed-out', interrupted: 'interrupted' } as const)[
      result.status
    ];
    const isBad = (test: Test) =>
      test.status !== 'skipped' && test.status !== 'not-run' && test.status !== (test.expectedStatus ?? 'passed');
    const failed = status === 'passed' && (errors.length > 0 || tests.some(isBad));
    this.file!.finish({
      ...this.extent(all),
      projects: this.config!.projects.map((project) => project.name).filter(Boolean),
      complete: status === 'passed' || status === 'failed',
      status: failed ? 'failed' : status,
      errors,
      tests,
    });
  }

  private arguments() {
    // Playwright has them since 1.62. A reporter runs in the process of the command.
    const { argv } = this.config as { argv?: string[] };
    return readArguments(argv ?? process.argv.slice(1));
  }

  private extent(tests: TestCase[]): Extent {
    const { scope, scopeReason } = this.arguments();
    if (scope !== 'full') return { scope, scopeReason };
    return extent(readFocus(tests));
  }
}

export default SpecknitReporter;

function getShard({ shard }: FullConfig): { index: number; total: number } {
  return shard ? { index: shard.current, total: shard.total } : { index: 1, total: 1 };
}

/**
 * Whether `test.only` left tests out. Playwright has no public way to ask, so
 * the answer is unknown if it changes the private one.
 */
function readFocus(tests: TestCase[]): { filtered: string[]; unknown: string[] } {
  const focused = (entity: TestCase | Suite) => (entity as unknown as { _only?: unknown })._only;
  for (const test of tests) {
    if (typeof focused(test) !== 'boolean') return { filtered: [], unknown: ['Playwright does not tell its focus'] };
    for (let entity: TestCase | Suite | undefined = test; entity; entity = entity.parent) {
      if (focused(entity)) return { filtered: ['test.only'], unknown: [] };
    }
  }
  return { filtered: [], unknown: [] };
}

function readTest(test: TestCase): Test {
  const attempts = test.results.flatMap(readAttempt);
  const last = attempts.at(-1);
  let status: Test['status'] = last?.status === 'passed' ? 'passed' : 'failed';
  if (test.expectedStatus === 'skipped') status = 'skipped';
  // after a failure in a serial suite, or when the run was stopped
  else if (!last || test.results.at(-1)?.status === 'skipped') status = 'not-run';
  const isExpected = test.expectedStatus === 'failed' || test.expectedStatus === 'skipped';
  return {
    id: test.id,
    ...declared(test),
    ...inProject(test),
    title: test.title,
    ...(test.repeatEachIndex > 0 && { repeat: test.repeatEachIndex }),
    status,
    ...(isExpected && { expectedStatus: test.expectedStatus as 'failed' | 'skipped' }),
    attempts: status === 'not-run' || status === 'skipped' ? [] : attempts,
  };
}

function readAttempt({ retry, status, duration }: TestResult): Attempt[] {
  if (status === 'skipped') return [];
  const name = ({ passed: 'passed', failed: 'failed', timedOut: 'timed-out', interrupted: 'interrupted' } as const)[status];
  return [{ retry, status: name, durationMs: duration }];
}

/** The file, and the positions in it. A helper in another file has none here. */
function declared(test: TestCase): Pick<Test, 'file' | 'line' | 'column' | 'suite' | 'suiteLocations'> {
  const suites: Suite[] = [];
  let parent: Suite | undefined = test.parent;
  for (; parent?.type === 'describe'; parent = parent.parent) suites.unshift(parent);
  const file = parent?.location?.file ?? test.location.file;
  const place = (location?: { file: string } & Location) =>
    location?.file === file ? { line: location.line, column: location.column } : null;
  return {
    file,
    ...place(test.location),
    suite: suites.map((suite) => suite.title),
    suiteLocations: suites.map((suite) => place(suite.location)),
  };
}

function inProject(test: TestCase): { project?: string } {
  const project = test.parent.project()?.name;
  return project ? { project } : {};
}

/**
 * Playwright gives the error of `afterAll` to the test that ran last, although
 * it is about all tests before it. The step does not name its suite, so the
 * file is the narrowest scope.
 */
function hookErrors(test: TestCase): RunError[] {
  const last = test.results.at(-1);
  const failed = (steps: TestStep[]): TestStep[] =>
    steps.flatMap((step) => {
      const isHook = step.category === 'hook' && step.title.startsWith('afterAll');
      return isHook && step.error ? [step] : failed(step.steps);
    });
  return failed(last?.steps ?? []).map((step) => ({
    message: `${step.title}: ${message(step.error)}`,
    file: declared(test).file,
    ...inProject(test),
  }));
}
