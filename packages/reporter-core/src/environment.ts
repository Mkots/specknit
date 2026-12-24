import { execFileSync } from 'node:child_process';
import { existsSync, realpathSync } from 'node:fs';
import { dirname, isAbsolute, join, relative, sep } from 'node:path';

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

/** The commit that is checked out, if there is no change to it. */
export function cleanCommit(root: string): string | undefined {
  const git = (...args: string[]) =>
    execFileSync('git', args, { cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] });
  try {
    if (git('status', '--porcelain') !== '') return undefined;
    return git('rev-parse', '--verify', 'HEAD').trim();
  } catch {
    return undefined;
  }
}
