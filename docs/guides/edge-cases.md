# Edge cases

A requirement can have passing tests and still leave something open. "At least $10" says nothing about $10.001, or about
the same request twice. `/specknit-edges` looks for such cases, before the plan or in a feature that exists:

```text
/specknit-edges --feature withdrawals
/specknit-edges --requirement withdrawals/fr-001
```

It proposes concrete inputs, each with the result that your documents define and where they do, or with a question if they
allow several. It changes nothing before you answer. Then the decisions go into `edges.md`, and accepted cases into
[`scenarios.md`](../verification/scenarios.md) as well:

```markdown
| Case | Requirement | Decision | Expected | Source | Reason | Decided by | Checked against |
|---|---|---|---|---|---|---|---|
| Withdraw $10.001 | FR-001 | accepted | It is rejected | spec.md#clarifications | | Ada | 1-3f2a9c1b |
| Submit the same withdrawal twice | FR-001 | open | One withdrawal or two? | | | | 1-3f2a9c1b |
| Withdraw on a leap day | FR-001 | dismissed | | | Dates do not matter here | Ada | 1-3f2a9c1b |
```

`specknit edges` joins both documents with the trace, offline and without a guess:

| State | Meaning |
|---|---|
| covered | A scenario has the case, and its tests are linked to the current revision of the requirement |
| missing | The result is defined, but the scenario or a test is absent |
| unresolved | Nobody has decided it, or the line lacks something, such as the reason of a dismissal |
| dismissed | A person decided against it, with a reason and a name |
| not applicable | It cannot happen here |

- Covered does not mean passed. The results of the tests are shown next to the state and do not change it.
- **Checked against** is a fingerprint of the requirement, which the output shows. When the revision or the text changes, the
  case needs another look.
- `/specknit-clarify` asks the open questions, `/specknit-tasks` makes a task for each missing case, and the output names
  the tasks that quote it. Repeat the analysis as often as you like: it starts from what is there.
- The exit code is `1` while a case is missing, unresolved or needs another look. [`specknit gate`](../verification/gate.md) looks at `edges.md` too.
