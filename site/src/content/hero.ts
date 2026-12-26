const category = 'Requirements verification for AI-assisted development';

/** tests/site.rs compares the promise with the READMEs and the packages. */
// [impl:site/fr-001#3]
// [impl:site/fr-021#1]
export const hero = {
  category,
  title: ['Verify what your AI agents', 'actually built.'],
  sentence: 'Trace requirements to implementation, validate test evidence, detect outdated work and enforce quality policies in CI.',
  install: 'npm install -g specknit',
  skills: 'With skills for Claude Code. The checks work without them, for requirements that you write by hand.',
  /** For search engines and previews of links. */
  description: `${category}: trace requirements to code and tests, find what is outdated, and enforce quality policies in CI.`,
};
