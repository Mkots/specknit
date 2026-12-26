type State = { event: string; text: string; recorded: string };

const recorded = import.meta.glob<string>('./states/*.txt', { query: '?raw', import: 'default', eager: true });
const from = (name: string) => {
  const text = recorded[`./states/${name}.txt`];
  if (text === undefined) throw new Error(`${name} is not recorded`);
  return text;
};

const events: State[] = [
  {
    event: 'All is current',
    text: 'The code and the test belong to revision 1, the test passed, and a person reviewed what it checks.',
    recorded: from('1-current'),
  },
  {
    event: 'Requirement changes',
    text: 'It gets revision 2. The old test still has its passed result, but it belongs to a requirement that no longer exists.',
    recorded: from('2-raised'),
  },
  {
    event: 'Tags are updated',
    text: 'The agent adapts the test and the tags, and everything is linked again. The last test run was about the old files, so it counts for nothing.',
    recorded: from('3-tagged'),
  },
  {
    event: 'Test fails',
    text: 'The agent has changed the tag of the function and not what it does. A link alone would have hidden that.',
    recorded: from('4-failed'),
  },
  {
    event: 'Test passes',
    text: 'The code is repaired. What nobody has looked at yet is whether the new test checks the new requirement.',
    recorded: from('5-passed'),
  },
  {
    event: 'Review is renewed',
    text: 'A person looked at the test. Linked, tested and reviewed: the policy is satisfied.',
    recorded: from('6-reviewed'),
  },
];

/** The parts of a recorded state: files after `== `, runs after `$ `. */
function parts(text: string, mark: string): { name: string; lines: string[] }[] {
  const found = text.split(new RegExp(`^${mark}`, 'm')).slice(1);
  return found.map((part) => {
    const [name = '', ...lines] = part.trimEnd().split('\n');
    return { name, lines };
  });
}

const names: Record<string, string> = {
  'specs/001-greeting/spec.md': 'Requirement',
  'src/greeting.ts': 'Code',
  'src/greeting.test.ts': 'Test',
};

function read({ event, text, recorded }: State, index: number) {
  const [files = '', ...runs] = recorded.split(/^(?=\$ )/m);
  const before = events[index - 1]?.recorded.split('\n');
  return {
    number: index + 1,
    event,
    text,
    files: parts(files, '== ').map(({ name, lines }) => ({
      name: names[name],
      path: name,
      lines: lines.map((line) => ({ text: line, changed: before !== undefined && line !== '' && !before.includes(line) })),
    })),
    runs: parts(runs.join(''), '\\$ ').map(({ name, lines }) => ({
      command: name,
      lines,
      passed: lines.at(-1) === 'ok' || Boolean(lines[0]?.startsWith('PASS')),
    })),
  };
}

/**
 * One feature on its way through a change. tests/site.rs makes each state again
 * and compares the output.
 */
// [impl:site/fr-022#1]
export const states = {
  rule: 'require_current_review = true',
  note: 'Real output of specknit, abridged and with shortened paths.',
  all: events.map(read),
};
