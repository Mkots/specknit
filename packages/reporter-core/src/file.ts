import { lstatSync, mkdirSync, readdirSync, realpathSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from 'node:path';
import { below, findProject, findRunId, fingerprint, real } from './environment.js';
import type { Report, RunError, Shard, Test } from './report.js';

export interface ReporterOptions {
  /**
   * A name for what this configuration runs, unique in the project, such as
   * `cart-unit`. Letters, digits, `.`, `_` and `-`.
   */
  sourceId: string;
  /**
   * A directory for the report, or a file if it ends with `.json`. Starts at
   * the root of the project. A place in the project must not be a link out of
   * it; to write somewhere else, name that place.
   * @default '.specknit/results'
   */
  output?: string;
  /** @default the directory with `.specify/` around the configuration */
  projectRoot?: string;
  /** @default SPECKNIT_RUN_ID, or the ID of the workflow in CI, or `local` */
  runId?: string;
}

/** What a reporter knows when a run starts. */
export interface Start {
  runner: string;
  runnerVersion: string;
  reporter: { name: string; version: string };
  /** The directory of the configuration. */
  workspace: string;
  shard: Shard;
}

/** What it knows at the end. Files are absolute. */
export type Result = Pick<
  Report,
  'scope' | 'scopeReason' | 'projects' | 'complete' | 'status' | 'errors' | 'tests'
>;

const HOME = '.specknit';

// [impl:reporters/fr-017#2]
/**
 * The report of one run. It exists from the start, marked as incomplete, so
 * that nothing older can be taken for it if the run ends early.
 */
export class ReportFile {
  readonly path: string;
  private readonly root: string;
  private readonly head: Omit<Report, keyof Result | 'root' | 'finishedAt'>;

  constructor(
    options: ReporterOptions,
    private readonly start: Start,
  ) {
    const { sourceId } = options;
    if (!/^[A-Za-z0-9][A-Za-z0-9._-]*$/.test(sourceId ?? '')) {
      throw new Error(
        `the option \`sourceId\` has to name what this configuration runs, with letters, digits, ".", "_" and "-", not ${JSON.stringify(sourceId)}`,
      );
    }
    this.root = options.projectRoot ? real(resolve(options.projectRoot)) : findProject(start.workspace);
    this.path = place(this.root, options.output, sourceId, start.shard);
    this.head = {
      schemaVersion: 1,
      runner: start.runner,
      runnerVersion: start.runnerVersion,
      reporter: start.reporter,
      runId: options.runId ?? findRunId(),
      sourceId,
      startedAt: new Date().toISOString(),
      shard: start.shard,
    };
    prepare(this.root, this.path, start.shard);
    Object.assign(this.head, fingerprint(this.root));
    this.write(this.workspace() ?? '.', {
      scope: 'unknown',
      scopeReason: 'the run has only started',
      complete: false,
      status: 'interrupted',
      errors: [],
      tests: [],
    });
  }

  finish(result: Result): void {
    const files = [...result.tests, ...result.errors].flatMap(({ file }) => file ?? []);
    let root = this.workspace();
    // Projects of a runner can be next to its configuration.
    if (root === undefined || files.some((file) => !below(join(this.root, root!), file))) root = '.';
    const from = join(this.root, root);
    const move = <T extends Test | RunError>(entry: T): T => {
      if (entry.file === undefined) return entry;
      const file = below(from, entry.file);
      if (file === undefined) throw new Error(`${entry.file} is not in the project ${this.root}`);
      return { ...entry, file };
    };
    this.write(
      root,
      { ...result, tests: result.tests.map(move), errors: result.errors.map(move) },
      new Date().toISOString(),
    );
  }

  private workspace(): string | undefined {
    return below(this.root, this.start.workspace);
  }

  /** Readers see the old report or the new one, never a part. */
  private write(root: string, result: Result, finishedAt?: string): void {
    const report: Report = { ...this.head, root, ...(finishedAt && { finishedAt }), ...result };
    const temporary = join(dirname(this.path), `.${basename(this.path)}.${process.pid}`);
    // One that a killed process with the same ID left, or a link.
    rmSync(temporary, { force: true });
    try {
      writeFileSync(temporary, `${JSON.stringify(report, null, 1)}\n`, { flag: 'wx' });
      renameSync(temporary, this.path);
    } catch (error) {
      rmSync(temporary, { force: true });
      throw error;
    }
  }
}

function suffix({ index, total }: Shard): string {
  return total > 1 ? `.${index}-of-${total}` : '';
}

function place(root: string, output: string | undefined, sourceId: string, shard: Shard): string {
  const part = suffix(shard);
  const target = resolve(root, output ?? join(HOME, 'results'));
  if (target.endsWith('.json')) return `${target.slice(0, -'.json'.length)}${part}.json`;
  return join(target, `${sourceId}${part}.json`);
}

/**
 * Refuse a directory below the project if a link on the way to it leads out.
 * One that is named outside of the project is the choice of the user.
 */
function refuseLinks(root: string, dir: string): void {
  const way = relative(root, dir);
  if (way === '' || isAbsolute(way) || way.split(sep)[0] === '..') return;
  let at = root;
  for (const name of way.split(sep)) {
    at = join(at, name);
    if (!lstatSync(at, { throwIfNoEntry: false })) return;
    let target: string;
    try {
      target = realpathSync(at);
    } catch (error) {
      throw new Error(`refusing to write to ${dir}: the link ${at} cannot be followed`, { cause: error });
    }
    if (below(root, target) === undefined) {
      throw new Error(
        `refusing to write to ${dir}: the link ${at} leads out of the project to ${target}; to have the report there, name that directory in the option \`output\``,
      );
    }
  }
}

/** Make the directory, and remove what an earlier division into shards left. */
function prepare(root: string, path: string, shard: Shard): void {
  const dir = dirname(path);
  refuseLinks(root, dir);
  mkdirSync(dir, { recursive: true });
  const home = join(root, HOME);
  const ignore = join(home, '.gitignore');
  // A link counts as a file, also one that leads nowhere.
  if (path.startsWith(home + sep) && !lstatSync(ignore, { throwIfNoEntry: false })) {
    writeFileSync(ignore, '*\n');
  }
  const stem = basename(path).slice(0, -(suffix(shard).length + '.json'.length));
  for (const name of readdirSync(dir)) {
    if (!name.startsWith(stem)) continue;
    const found = /^(?:\.\d+-of-(\d+))?\.json$/.exec(name.slice(stem.length));
    if (found && Number(found[1] ?? 1) !== shard.total) rmSync(join(dir, name));
  }
  rmSync(path, { force: true });
}
