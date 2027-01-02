import { address } from './source';

const group = (label: string, directory: string, pages: string[]) => ({
  label,
  items: pages.map((page) => ({ slug: address(`${directory}/${page}.md`) })),
});

/** All pages, in the order in which they are read. */
// [impl:documentation/fr-001-order#1]
export const sidebar = [
  { slug: address('README.md') },
  group('Getting started', 'getting-started', ['installation', 'modes', 'workflow', 'upgrading']),
  group('Concepts', 'concepts', ['requirements', 'dependencies', 'responsibility']),
  group('Guides', 'guides', ['existing-project', 'edge-cases', 'stack-and-decisions', 'brief', 'edit-hook', 'order-of-tasks', 'claims', 'integration', 'review-of-a-change', 'implementation-loop', 'tagging-vitest-and-playwright', 'linter-as-evidence', 'changes', 'revisions', 'history', 'files-without-a-requirement', 'without-the-skills', 'rewrite', 'writing-a-reporter']),
  group('Verification', 'verification', ['status', 'gate', 'policies', 'test-results', 'rust', 'vitest-and-playwright', 'focused-test-runs', 'matrix', 'scenarios', 'joint-changes', 'old-tests', 'review-of-assertions']),
  group('Integrations', 'integrations', ['ci', 'reports', 'monorepos']),
  group('Security', 'security', ['approvals', 'weaker-checks']),
  group('Reference', 'reference', ['commands', 'configuration']),
  group('Architecture', 'architecture', ['overview']),
  group('Migrations', 'migrations', ['0.9', '0.8', '0.7', '0.6', '0.5', '0.4', '0.3', '0.2']),
];
