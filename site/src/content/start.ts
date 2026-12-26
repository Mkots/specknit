import { hero } from './hero';

// [impl:site/fr-019#1]
export const start = {
  own: {
    commands: [hero.install, 'cd your-repo', 'specknit init --minimal'],
    /** In Claude Code, in this order. */
    skills: ['/specknit-specify', '/specknit-plan', '/specknit-tasks', '/specknit-implement'],
    finally: 'specknit trace',
  },
  example: {
    commands: [
      hero.install,
      'git clone https://github.com/Mkots/specknit',
      'cd specknit/examples/turborepo',
      'specknit trace',
    ],
  },
};

/** Paths are marked as in Markdown. */
// [impl:site/fr-020#1]
export const barrier = [
  { title: 'One command installs it', text: 'On Linux and macOS, with Node.js 18 or newer, or as an executable without it.' },
  {
    title: 'It stays a normal Git repository',
    text: '`specknit init` adds text files in `.specify/` and `.claude/`, and overwrites none of yours.',
  },
  {
    title: 'You can remove it at any time',
    text: 'The links in your code are comments. Delete them or leave them: your project runs without specknit.',
  },
  {
    title: 'Already on Spec Kit?',
    text: 'Try it on a branch. The skills have names of their own, but both tools keep their documents in `.specify/`.',
  },
];
