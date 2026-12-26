import linked from './trace-linked.txt?raw';
import stale from './trace.txt?raw';

export type Line = { text: string; kind: 'item' | 'detail' | 'count' | 'good' | 'bad' | 'space' };

function kind(text: string): Line['kind'] {
  if (text === '') return 'space';
  if (text === 'ok') return 'good';
  if (text === 'not ok') return 'bad';
  if (text.startsWith('✘')) return 'item';
  return text.trim().startsWith('•') ? 'detail' : 'count';
}

const lines = (output: string) =>
  output
    .trimEnd()
    .split('\n')
    .map((text): Line => ({ text: text.trim(), kind: kind(text) }));

/**
 * What specknit prints for examples/turborepo, before and after FR-001 went
 * from #1 to #2, with lines left out. tests/site.rs compares it with real runs.
 */
// [impl:site/fr-003#2]
export const terminal = {
  command: 'specknit trace',
  linked: lines(linked),
  /** The change between the runs. The ID itself is in the component. */
  change: { text: 'You change a requirement and raise its revision', file: 'specs/001-greeting/spec.md' },
  stale: lines(stale),
  note: 'Real output for the example project, abridged: as it is, and after FR-001 went from #1 to #2.',
};
