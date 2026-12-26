import { docs } from './links';

export type Feature = {
  picture: 'gate' | 'impact' | 'evidence' | 'loop' | 'workspace' | 'rewrite';
  title: string;
  text: string;
  command: string;
  href: string;
};

// [impl:site/fr-007#3]
export const features: Feature[] = [
  {
    picture: 'gate',
    title: 'Know whether your policy is satisfied',
    text: 'Links, test results, scenarios, edge cases and reviews in a single answer. You set how much each requirement needs. A pass does not prove that the tests are good: it shows which ones a person reviewed.',
    command: 'specknit gate',
    href: docs('verification/gate'),
  },
  {
    picture: 'evidence',
    title: 'Trust only tests that really ran',
    text: 'A link to a test is not enough: the last run has to have passed, and be newer than the code. Reads results of Rust, Vitest and Playwright tests.',
    command: 'specknit verify',
    href: docs('verification/test-results'),
  },
  {
    picture: 'impact',
    title: 'See what a change can reach',
    text: 'Requirements can rely on each other across features. See which ones a change reaches, and which tests deserve a look.',
    command: 'specknit impact',
    href: docs('guides/changes'),
  },
  {
    picture: 'loop',
    title: 'Let the agent work, with a reviewer',
    text: 'Workers implement the tasks, and a reviewer who does not know how the change came to be checks each one. Limits stop it when it gets stuck.',
    command: '/specknit-auto',
    href: docs('guides/implementation-loop'),
  },
  {
    picture: 'workspace',
    title: 'Check only the packages you changed',
    text: 'A pnpm workspace is one project. Any package can implement or test a requirement, and a pull request checks only the packages it affects.',
    command: 'specknit tests',
    href: docs('integrations/monorepos'),
  },
  {
    picture: 'rewrite',
    title: 'Rewrite an application, then compare',
    text: 'Describe what an existing application does, hand over a specification that stands alone, and compare both systems at the end.',
    command: '/specknit-extract',
    href: docs('guides/rewrite'),
  },
];

export const comparison = {
  checked: { text: '25 December 2026', date: '2026-12-25' },
  rows: [
    { topic: 'Runs on', specknit: 'One executable, installed with npm or on its own', specKit: 'Python 3.11 or newer, and uv' },
    { topic: 'Coding agents', specknit: 'Skills for Claude Code only. The checks need no agent', specKit: 'Many, through integrations' },
    {
      topic: 'Requirement IDs',
      specknit: 'With a revision, in the documents, the code and the tests',
      specKit: 'In the specification and other documents',
    },
    {
      topic: 'Finding stale code',
      specknit: 'A command compares revisions, with the same answer every time and in CI',
      specKit: 'The agent compares the code with the documents (converge)',
    },
    {
      topic: 'Test results',
      specknit: 'Read from the last run, for each requirement',
      specKit: 'The agent runs the tests while it implements',
    },
    { topic: 'Extensions and presets', specknit: 'None', specKit: 'Yes, with catalogs from the community' },
    { topic: 'Bug fixing, idea assessment', specknit: 'None', specKit: 'Yes, as bundled extensions' },
    { topic: 'License', specknit: 'MIT', specKit: 'MIT' },
  ],
};
