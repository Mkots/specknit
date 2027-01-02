# Joint changes

If a requirement stayed the same, but both its code and its test changed, somebody may have changed the test to match broken code. Every test passes then, and
every link fits. specknit cannot tell whether that happened, but it can tell where to look.

*Since 0.9.0.*

```sh
specknit impact --base origin/main
```

```text
Code and tests that changed since origin/main
  req:shop/fr-001#1: its code and its test changed, the requirement did not  (joint.changed)
      impl:shop/fr-001#1  web/shop.ts:1  the declaration changed
      test:shop/fr-001#1  web/shop.test.ts:4  the declaration changed
      Does the test still check what the requirement says?
```

`specknit gate` shows the same with `--base` or `--revision-base`. A repair often changes both sides for a good reason, so this is a question and no defect. It changes no verdict and no exit
code. Assertions are not counted: an inverted expectation has as many as before.

## What counts

- **The requirement** is the same if its revision and its text are, or if a person [confirmed](../guides/revisions.md) the new text as editorial.
- **The code** changed if one of these did. The output says which, and the most exact ones come first:

  | `what` | Meaning |
  |---|---|
  | `declaration` | The function or other declaration at the tag |
  | `file` | Something else in the file of the tag, which can belong to another requirement |
  | `binding` | A file that [`bindings.toml`](gate.md#files-that-no-tag-reaches) names as implementation |

- **The test** changed if its declaration did, or something that it [relies on](scenarios.md#what-a-test-relies-on), such as a helper, a fixture or a snapshot. Those have `input`, with the way
  from the test. So does an import that gives a name in the test another meaning. A suite or module around the test counts if somebody switches it off.
- Comments and white space do not count in JavaScript, TypeScript and Rust, and neither do tests in the file of the code. In other languages, every change of a file counts.
- Each requirement of a test is judged on its own. The first test of a requirement is no changed test.

**Not found** is a change in a file that the code uses, if the file has neither a tag of the requirement nor a binding. Neither is a test that does not run any more
for a reason outside of its file, such as a setting of the runner: it has no result, which [`specknit verify`](test-results.md) reports.

## Codes

| Code | Meaning | The rule asks for a review |
|---|---|---|
| `joint.changed` | Code and test changed, the requirement did not | yes |
| `joint.text_changed` | Likewise, and the text is another one at the same revision | yes |
| `joint.new_revision` | Likewise, and the requirement has a new revision | only if its text is the same |
| `joint.tag_removed` | A tag that the requirement had is gone, or does not belong to it any more | yes |
| `joint.scenario_removed` | A scenario of the requirement is gone or does not apply any more | no, see [Weaker checks](../security/weaker-checks.md) |
| `joint.unknown` | The code changed, and nobody can tell whether the test did, for example because of an import that cannot be resolved | yes |

`--json` has them in `joint_changes.findings`, with the IDs, the paths, the reason and the commit of the base. In the gate, `joint_changes` is `null` without a base, and has `unknown` with the reason if the base
cannot be compared. An empty list always means that somebody looked.

*Since 0.10.0.* [Old tests on new code](old-tests.md) find out whether the behaviour changed.

## Demand a review

```toml
[policy]
level = "standard"
require_review_on_joint_change = true   # or "warning"
```

The gate then fails until all scenarios that name the test for this requirement have a current [recorded review](scenarios.md#reviews-of-scenarios). A review is about the test as it is, so one from before the
change does not count. The rule needs a base. With the profile `ci`, a missing one is an error (`joint.no_base`), and so is one that cannot be compared (`joint.unusable`). The rule is off in every
level, and it is for the whole project, not for single paths.

Without a requirement in it, as for a `scenarios.md` that cannot be read, `joint.unknown` cannot be reviewed. Repair the file. If it is the one of the base, use
`"warning"` until the repair is merged.

To keep an agent from recording the review itself, protect `reviews.json` with [approvals](../security/approvals.md).
