export type Problem = { problem: string; text: string; answer: string };

/** Commands in the answers are marked as in Markdown. */
// [impl:site/fr-018#1]
export const problems: Problem[] = [
  {
    problem: 'Requirements and code drift apart',
    text: 'An agent changes ten files in a minute. The specification still says what you wanted last week.',
    answer: 'Each requirement has an ID with a revision, and the code and the tests made for it carry the same one.',
  },
  {
    problem: 'After a change, what is still correct?',
    text: 'You rewrite one sentence of a requirement. Finding what was built on the old one means searching by hand.',
    answer: 'Raise the revision, and `specknit trace` names each piece of code and each test that still belongs to the old one.',
  },
  {
    problem: 'Asking the agent is no proof',
    text: 'Ask a model twice whether everything is done, and you may get two answers.',
    answer: '`specknit gate` calls no model. It compares IDs and test results, and gives one verdict, for you and for CI.',
  },
];
