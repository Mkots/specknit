/** The format that schemas/README.md describes. */

// [impl:reporters/fr-001#1]
export interface Report {
  schemaVersion: 1;
  runner: string;
  runnerVersion?: string;
  reporter?: { name: string; version: string };
  runId: string;
  sourceId: string;
  root: string;
  /** Only if nothing differed from it. */
  commit?: string;
  /** Files with the IDs of their content in Git, or `null` for one that was gone. */
  workingTree?: { commit: string; files: Record<string, string | null> };
  startedAt: string;
  finishedAt?: string;
  scope: Scope;
  scopeReason?: string;
  shard: Shard;
  projects?: string[];
  complete: boolean;
  status: 'passed' | 'failed' | 'timed-out' | 'interrupted';
  errors: RunError[];
  tests: Test[];
}

export type Scope = 'full' | 'filtered' | 'unknown';

export interface Shard {
  index: number;
  total: number;
}

export interface Location {
  line: number;
  column: number;
}

/** An error that belongs to no single test. */
export interface RunError extends Partial<Location> {
  message: string;
  file?: string;
  project?: string;
  suite?: string[];
  suiteLocations?: (Location | null)[];
}

export interface Test extends Partial<Location> {
  id: string;
  file: string;
  project?: string;
  suite: string[];
  suiteLocations?: (Location | null)[];
  title: string;
  repeat?: number;
  status: 'passed' | 'failed' | 'skipped' | 'not-run';
  expectedStatus?: 'passed' | 'failed' | 'skipped';
  attempts?: Attempt[];
}

export interface Attempt {
  retry: number;
  status: 'passed' | 'failed' | 'timed-out' | 'interrupted' | 'skipped';
  durationMs?: number;
}

/** Whether everything that the configuration selects was meant to run. */
export interface Extent {
  scope: Scope;
  scopeReason?: string;
}

/** The first of several reasons that make a run less than a full one. */
export function extent(reasons: { filtered: string[]; unknown: string[] }): Extent {
  const { filtered, unknown } = reasons;
  if (filtered.length > 0) return { scope: 'filtered', scopeReason: filtered.join(', ') };
  if (unknown.length > 0) return { scope: 'unknown', scopeReason: unknown.join(', ') };
  return { scope: 'full' };
}

/** A message without colors, short enough for a report. */
export function message(error: unknown): string {
  const { message, value } = (error ?? {}) as { message?: unknown; value?: unknown };
  const text = String(message ?? value ?? error);
  // eslint-disable-next-line no-control-regex
  const plain = text.replace(/\u001b\[[0-9;]*m/g, '').trim();
  return plain.length > 2000 ? `${plain.slice(0, 2000)}…` : plain;
}
