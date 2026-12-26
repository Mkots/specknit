import { spawn, type ChildProcess } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { Ajv2020 } from 'ajv/dist/2020.js';
import addFormats from 'ajv-formats';
import type { Report } from '../src/index.js';

const schemas = join(import.meta.dirname, '../../../schemas');

const ajv = new Ajv2020({ allErrors: true });
addFormats.default(ajv);
export const fits = ajv.compile(readJson(join(schemas, 'test-report.v1.schema.json')) as object);

export function readJson(file: string): unknown {
  return JSON.parse(readFileSync(file, 'utf8'));
}

/** The published examples of one kind, by name. */
export function examples(kind: 'valid' | 'malformed' | 'contradictory'): [string, unknown][] {
  const dir = join(schemas, 'examples', kind);
  return readdirSync(dir).map((name) => [name, readJson(join(dir, name))]);
}

export interface Run {
  code: number | null;
  output: string;
}

/** A project in which a real runner runs. */
export class Project {
  readonly root: string;

  /** In `home`, from where the packages of the workspace are found. */
  constructor(home: string, files: Record<string, string>) {
    const projects = join(home, '.projects');
    mkdirSync(join(projects), { recursive: true });
    this.root = mkdtempSync(join(projects, 'p-'));
    this.write({ '.specify/.keep': '', 'package.json': '{ "type": "module" }', ...files });
  }

  write(files: Record<string, string>): void {
    for (const [name, text] of Object.entries(files)) {
      const file = join(this.root, name);
      mkdirSync(dirname(file), { recursive: true });
      writeFileSync(file, text);
    }
  }

  /** Start a command of a package, or Node.js with these arguments, in `dir` of the project. */
  start(args: string[], options?: Options): Started;
  start(script: string, args: string[], options?: Options): Started;
  start(first: string | string[], second: string[] | Options = [], third: Options = {}): Started {
    if (Array.isArray(first)) return this.node(first, second as Options);
    return this.node([first, ...(second as string[])], third);
  }

  private node(args: string[], { dir = '.', env = {} }: Options = {}): Started {
    // not what the tests themselves run in
    const inherited = Object.entries(process.env).filter(([name]) => !/^(VITEST|GITHUB_|CI|NODE_ENV|SPECKNIT_)/.test(name));
    const child = spawn(process.execPath, args, {
      cwd: join(this.root, dir),
      env: { ...Object.fromEntries(inherited), ...env },
      stdio: ['ignore', 'pipe', 'pipe'],
    });
    let output = '';
    child.stdout.on('data', (data) => (output += data));
    child.stderr.on('data', (data) => (output += data));
    const ended = new Promise<Run>((resolve) => child.on('close', (code) => resolve({ code, output })));
    return { child, ended };
  }

  /** Wait until a test in the runner has written this file. */
  async reached(name: string, { child }: Started): Promise<void> {
    while (!existsSync(join(this.root, name))) {
      if (child.exitCode !== null) throw new Error('the runner ended');
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
  }

  /** A report, which has to be as the schema says. */
  report(name = 'unit'): Report {
    const report = readJson(join(this.root, '.specknit/results', `${name}.json`));
    if (!fits(report)) throw new Error(ajv.errorsText(fits.errors));
    return report as unknown as Report;
  }

  reports(): string[] {
    try {
      return readdirSync(join(this.root, '.specknit/results')).sort();
    } catch {
      return [];
    }
  }
}

interface Options {
  dir?: string;
  env?: Record<string, string>;
}

export interface Started {
  child: ChildProcess;
  ended: Promise<Run>;
}

/** The file behind a command, such as `vitest`. */
export function command(home: string, name: string, file: string): string {
  const manifest = createRequire(join(home, 'x.js')).resolve(`${name}/package.json`);
  return join(dirname(manifest), file);
}

/** `file:line:column project title: status` of each test. */
export function outline(report: Report): string[] {
  return report.tests.map(
    ({ file, line, column, project, suite, title, status }) =>
      `${file}:${line}:${column} ${project ? `[${project}] ` : ''}${[...suite, title].join(' > ')}: ${status}`,
  );
}

/**
 * Keep the reports of a project for `specknit reporter conformance`, which
 * `scripts/tasks/dogfood.sh` runs on them.
 */
export class Conformance {
  private readonly dir: string;

  constructor(reporter: string) {
    this.dir = join(schemas, '../.specknit/conformance', reporter);
    rmSync(this.dir, { recursive: true, force: true });
    mkdirSync(this.dir, { recursive: true });
  }

  /** The reports that a project has now, in the directory of a case. */
  keep(name: string, project: Project, prefix = ''): void {
    const reports = project.reports();
    if (reports.length === 0) throw new Error(`no report for the case ${name}`);
    mkdirSync(join(this.dir, name), { recursive: true });
    for (const report of reports) {
      copyFileSync(join(project.root, '.specknit/results', report), join(this.dir, name, prefix + report));
    }
  }

  /** What the runner cannot do, each with a reason. */
  leaveOut(reasons: Record<string, string>): void {
    const lines = Object.entries(reasons).map(([name, reason]) => `${name} = ${JSON.stringify(reason)}\n`);
    writeFileSync(join(this.dir, 'conformance.toml'), `[not_supported]\n${lines.join('')}`);
  }

  /** The cases that have reports. */
  cases(): string[] {
    return readdirSync(this.dir).filter((name) => !name.endsWith('.toml')).sort();
  }
}

/** All cases, as `specknit reporter conformance --list` has them. */
export const cases = readdirSync(join(schemas, 'conformance/valid')).sort();
