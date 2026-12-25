import output from './trace.txt?raw';

export type Line = { text: string; kind: 'item' | 'detail' | 'verdict' | 'space' };

function kind(text: string): Line['kind'] {
  if (text === '') return 'space';
  if (text.startsWith('✘')) return 'item';
  return text.startsWith(' ') ? 'detail' : 'verdict';
}

/**
 * What specknit prints for examples/turborepo after FR-001 went from #1 to #2,
 * with lines left out. tests/site.rs compares it with a real run.
 */
// [impl:site/fr-003#1]
export const terminal = {
  command: 'specknit trace',
  lines: output
    .trimEnd()
    .split('\n')
    .map((text): Line => ({ text: text.trim(), kind: kind(text) })),
  note: 'Real output for the example project, abridged, after FR-001 went from #1 to #2.',
};
