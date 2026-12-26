# Stack and decisions

Two questions come up before each plan: what does the project use today, and why? Both answers can be kept next to the
constitution, as ordinary Markdown. They are optional, and nothing changes for a project without them.

| Document in `.specify/memory/` | Has |
|---|---|
| `constitution.md` | principles and constraints |
| `stack.md` | the current technologies, what for, and where to verify them |
| `adr/0001-some-title.md` | one decision for the whole project, with alternatives, consequences and history |

The `plan.md` and `research.md` of a feature stay what they are: how it was designed at the time.

**The stack.** `/specknit-stack` proposes entries from the manifests, the CI and the code, and asks before it writes. By hand,
start with `specknit stack setup`:

```markdown
## Platform

| Area | Technology | Evidence | Decision |
|---|---|---|---|
| Language | Rust, with a minimum version | [`rust-version`](../../Cargo.toml) | - |
| JS/TS test discovery | oxc | [use](../../src/runners/js_tests) | [ADR-0001](adr/0001-js-test-discovery.md) |
```

Do not copy versions into it. If the label of a link is a word in backticks, `specknit stack` shows the current line of the file
with this word:

```text
Platform
  Language: Rust, with a minimum version  .specify/memory/stack.md:7
      Cargo.toml:5  rust-version = "1.100"
```

**Decisions.** `/specknit-adr <question>` compares the options with the constitution, the stack and the accepted decisions, and
drafts a record. `specknit adr new "Discover JavaScript tests with oxc"` only creates one. The next number is safe if
two sessions do it at once; two branches can still take the same one, which `specknit lint` reports after the merge.

- A record starts as **Proposed**. A person accepts or rejects it by changing its status. There is no command for that, and the
  skills do it only on your word.
- An accepted record is history. To change your mind, write a new one that names the old one after **Supersedes**. The old one
  stays in force until the new one is accepted. Then its status becomes **Superseded**, with a link after **Superseded by**.

**Who sees them.** `specknit context` and the brief include the entries and accepted decisions that are linked to the work, each
with the reason, and count the others. Only links that somebody wrote are followed:

- the plan, the research or the spec of the feature links to a record, or to a heading such as `stack.md#platform`. A link to the
  whole stack selects nothing
- a decision names the ID of a requirement, inside a sentence
- the evidence of an entry covers a file of the work, such as `src/runners/js_tests`
- an entry links to a decision, or an accepted decision to a heading of the stack

A superseded decision comes with its successor. `specknit query runners/fr-005` names the decisions about a requirement, and
`specknit query ADR-0001` the requirements of a decision.

**Checks.** `specknit lint` reports numbers that are used twice, an unknown status, links, evidence and requirements that do not
exist, and replacements that form a circle or that only one side knows.

The records are information and not part of the trace: they satisfy no need, and flashtrace gives the same result with and
without them. An ID alone on a line would define a requirement, and `lint` reports that. If a decision has to be traced, write a
design item in the plan and link the record there.

To protect decisions with [signatures](../security/approvals.md), add a rule:

```toml
[[approvals.rules]]
paths = [".specify/memory/adr/*.md"]
signers = ["ada"]
```

The pattern also covers proposals, so each draft in the repository needs a signature, too. A signature says that a person approved
this text for the repository. Whether the decision is accepted is only in its status, so sign again after you changed it.
