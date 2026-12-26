import { execFileSync } from 'node:child_process';
import { existsSync, lstatSync, readlinkSync, realpathSync } from 'node:fs';
import { dirname, isAbsolute, join, relative, sep } from 'node:path';
import type { Report } from './report.js';

/** The directory with `.specify/` around `start`, or else the repository. */
export function findProject(start: string): string {
  for (const mark of ['.specify', '.git']) {
    for (let dir = real(start); ; dir = dirname(dir)) {
      if (existsSync(join(dir, mark))) return dir;
      if (dir === dirname(dir)) break;
    }
  }
  throw new Error(
    `there is no .specify/ in ${start} or above, so the root of the project is unknown; run \`specknit init\`, or set the option \`projectRoot\``,
  );
}

/** Links resolved, because runners name some files by their link and some not. */
export function real(path: string): string {
  try {
    return realpathSync(path);
  } catch {
    return path;
  }
}

/** A path as reports have it, or `undefined` if it is not below `root`. */
export function below(root: string, path: string): string | undefined {
  const found = relative(root, real(path));
  if (found === '') return '.';
  if (isAbsolute(found) || found === '..' || found.startsWith(`..${sep}`)) return undefined;
  return found.split(sep).join('/');
}

/**
 * What joins the reports of one run. Outside of CI, each source has one report,
 * which the next run replaces, so there is nothing to tell apart.
 */
export function findRunId(env: NodeJS.ProcessEnv = process.env): string {
  if (env.SPECKNIT_RUN_ID) return env.SPECKNIT_RUN_ID;
  // Without the attempt: a job that is repeated belongs to the same run.
  if (env.GITHUB_RUN_ID) return `github-${env.GITHUB_RUN_ID}`;
  if (env.CI_PIPELINE_ID) return `gitlab-${env.CI_PIPELINE_ID}`;
  return 'local';
}

/** What was tested: a commit, or what differed from it. */
export type Fingerprint = Pick<Report, 'commit' | 'workingTree'>;

// [impl:fingerprint/fr-003#1]
/**
 * What is in the working tree now, so that a reader can compare the content of
 * each file. Empty without Git or a commit: then nobody can tell.
 */
export function fingerprint(root: string): Fingerprint {
  try {
    const git = (cwd: string, args: string[], input?: string) =>
      execFileSync('git', ['-c', 'core.fsmonitor=false', ...args], {
        cwd,
        encoding: 'utf8',
        input,
        stdio: ['pipe', 'pipe', 'ignore'],
        maxBuffer: 1 << 30,
        // Reporters of several packages run at the same time.
        env: { ...process.env, GIT_OPTIONAL_LOCKS: '0' },
      });
    const status = git(root, ['status', '--porcelain=v1', '-z', '--untracked-files=all', '--no-renames']);
    const commit = git(root, ['rev-parse', '--verify', 'HEAD']).trim();
    if (status === '') return { commit };
    const top = git(root, ['rev-parse', '--show-toplevel']).replace(/\n$/, '');
    const prefix = git(root, ['rev-parse', '--show-prefix']).replace(/\n$/, '');
    const files: Record<string, string | null> = {};
    const present: string[] = [];
    // Two letters and a space come before each path.
    for (const path of status.split('\0').map((entry) => entry.slice(3))) {
      // A directory is another repository, of which Git tells nothing.
      if (path === '' || path.endsWith('/') || !path.startsWith(prefix)) continue;
      const found = lstatSync(join(top, path), { throwIfNoEntry: false });
      if (found?.isDirectory()) continue;
      const name = path.slice(prefix.length);
      files[name] = null;
      if (found?.isSymbolicLink()) {
        // Git keeps where a link leads, not what is there.
        files[name] = git(root, ['hash-object', '--stdin'], readlinkSync(join(top, path))).trim();
      } else if (found) {
        present.push(name);
      }
    }
    if (present.length > 0) {
      const paths = present.map((name) => `${quoted(prefix + name)}\n`).join('');
      const ids = git(top, ['hash-object', '--stdin-paths'], paths).trim().split('\n');
      if (ids.length !== present.length) return {};
      present.forEach((name, index) => (files[name] = ids[index]!));
    }
    return { workingTree: { commit, files } };
  } catch {
    return {};
  }
}

/** A name for a list with one in each line. */
function quoted(name: string): string {
  if (!/^"|[\n\r]/.test(name)) return name;
  const escaped = name.replaceAll('\\', '\\\\').replaceAll('"', '\\"');
  return `"${escaped.replaceAll('\n', '\\n').replaceAll('\r', '\\r')}"`;
}
