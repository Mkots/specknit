import { readFileSync } from 'node:fs';
import {
  extent,
  message,
  ReportFile,
  type Attempt,
  type Extent,
  type Location,
  type ReporterOptions,
  type RunError,
  type Shard,
  type Test,
} from '@mkots/specknit-reporter-core';
import type { SerializedError } from 'vitest';
import type { Reporter, TestCase, TestModule, TestRunEndReason, TestSuite, Vitest } from 'vitest/node';
import manifest from '../package.json' with { type: 'json' };
import { readFocus } from './focus.js';

export type { ReporterOptions };

// [impl:reporters/fr-015#1]
/** Writes what Vitest collected and executed for `specknit verify`. */
export class SpecknitReporter implements Reporter {
  private vitest!: Vitest;
  private file: ReportFile | undefined;

  constructor(private readonly options: ReporterOptions) {}

  onInit(vitest: Vitest): void {
    this.vitest = vitest;
    if (vitest.config.watch) {
      vitest.logger.log('specknit: no report in watch mode, because a rerun has only some of the tests');
    }
  }

  onTestRunStart(): void {
    if (!this.vitest.config.watch) this.file = this.open();
  }

  onTestRunEnd(
    modules: ReadonlyArray<TestModule>,
    unhandled: ReadonlyArray<SerializedError>,
    reason: TestRunEndReason,
  ): void {
    if (this.vitest.config.watch) return;
    const file = this.file ?? this.open();
    const tests = modules.flatMap((module) => [...module.children.allTests()].map(readTest));
    const errors: RunError[] = [
      ...unhandled.map((error) => ({ message: message(error) })),
      ...modules.flatMap(readErrors),
    ];
    if (tests.some((test) => test.line === undefined)) {
      this.vitest.logger.error(
        'specknit: Vitest gives no positions of tests, so no requirement can be verified. Set `test.includeTaskLocation: true` in its configuration',
      );
    }
    const failed = errors.length > 0 && reason === 'passed';
    file.finish({
      ...this.extent(modules),
      projects: [...new Set(this.vitest.projects.map((project) => project.name))].filter(Boolean),
      complete: reason !== 'interrupted',
      status: failed ? 'failed' : reason,
      errors,
      tests,
    });
  }

  private open(): ReportFile {
    const { config } = this.vitest;
    const { index, count } = config.shard ?? { index: 1, count: 1 };
    const shard: Shard = { index, total: count };
    return new ReportFile(this.options, {
      runner: 'vitest',
      runnerVersion: this.vitest.version,
      reporter: { name: manifest.name, version: manifest.version },
      workspace: config.root,
      shard,
    });
  }

  private extent(modules: ReadonlyArray<TestModule>): Extent {
    const { config } = this.vitest;
    const filtered: string[] = [];
    const unknown: string[] = [];
    // Not in the types, but the only place that has the files of the command.
    const files = this.vitest as unknown as { filenamePattern?: string[] };
    if (!('filenamePattern' in files)) unknown.push('Vitest does not tell its filters');
    if (files.filenamePattern?.length) filtered.push(`files ${files.filenamePattern.join(' ')}`);
    const options = config as unknown as Record<string, unknown>;
    for (const [option, names] of Object.entries({
      testNamePattern: '--testNamePattern',
      project: '--project',
      changed: '--changed',
      // which also has the files of `--changed`
      ...(!options.changed && { related: 'related' }),
      tagsFilter: '--tags-filter',
    })) {
      const value = options[option];
      if (Array.isArray(value) ? value.length > 0 : value) filtered.push(names);
    }
    if (options.mergeReports) unknown.push('merged from other reports');
    const focus = modules.map(focusOf);
    if (focus.includes('filtered')) filtered.push('test.only');
    if (focus.includes('unknown')) unknown.push('a file with skipped tests has `only`');
    return extent({ filtered, unknown });
  }
}

export default SpecknitReporter;

function focusOf(module: TestModule): Extent['scope'] {
  const { task } = module as unknown as { task?: { containsOnly?: boolean } };
  const hasSkipped = [...module.children.allTests('skipped')].length > 0;
  return readFocus(task?.containsOnly, hasSkipped, () => readFileSync(module.moduleId, 'utf8'));
}

function readTest(test: TestCase): Test {
  const { state } = test.result();
  const fails = test.options.fails === true;
  // Vitest calls a test passed if it fails as declared.
  const status = (
    { passed: fails ? 'failed' : 'passed', failed: fails ? 'passed' : 'failed', skipped: 'skipped', pending: 'not-run' } as const
  )[state];
  const attempts = fails ? undefined : readAttempts(test, status);
  return {
    id: test.id,
    file: test.module.moduleId,
    ...test.location,
    ...inProject(test),
    ...suitesOf(test),
    title: test.name,
    status,
    ...(fails && { expectedStatus: 'failed' as const }),
    ...(attempts && { attempts }),
  };
}

/** Vitest counts the attempts and keeps only the last state. */
function readAttempts(test: TestCase, status: Test['status']): Attempt[] | undefined {
  if (status === 'skipped' || status === 'not-run') return [];
  const diagnostic = test.diagnostic();
  if (!diagnostic) return undefined;
  const { retryCount, duration } = diagnostic;
  const attempts = Array.from({ length: retryCount }, (_, retry): Attempt => ({ retry, status: 'failed' }));
  return [...attempts, { retry: retryCount, status, durationMs: duration }];
}

/** Errors of the file, and of the hooks of its suites. */
function readErrors(module: TestModule): RunError[] {
  const own = module.errors().map((error) => ({
    message: message(error),
    file: module.moduleId,
    ...inProject(module),
  }));
  const suites = [...module.children.allSuites()].flatMap((suite) => {
    const around = suitesOf(suite);
    const scope = {
      file: module.moduleId,
      ...inProject(suite),
      suite: [...around.suite, suite.name],
      suiteLocations: [...around.suiteLocations, suite.location ?? null],
    };
    return suite.errors().map((error) => ({ message: message(error), ...scope }));
  });
  return [...own, ...suites];
}

function inProject({ project }: TestCase | TestSuite | TestModule): { project?: string } {
  return project.name ? { project: project.name } : {};
}

/** The suites around a test or suite, from the outside. */
function suitesOf(entity: TestCase | TestSuite): { suite: string[]; suiteLocations: (Location | null)[] } {
  const suites: TestSuite[] = [];
  for (let parent = entity.parent; parent.type === 'suite'; parent = parent.parent) suites.unshift(parent);
  return {
    suite: suites.map((suite) => suite.name),
    suiteLocations: suites.map((suite) => suite.location ?? null),
  };
}
