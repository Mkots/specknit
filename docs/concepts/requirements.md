# Requirements and tags

Each requirement has an ID with a revision, and the code and the tests made for it carry the same one in a comment. A command
compares them.

## Features and groups

The directory `specs/001-login/` holds one feature and owns the ID group `login`. To create a feature:

```sh
specknit feature new "User login with password" --short-name login
```

The command picks the next number and creates `spec.md`. Without `--short-name`, the name comes from the description, and gets a
number if its group is taken. A `--short-name` that is taken is refused.

## How requirements are written

```markdown
#### FR-001: Session

`req:login/fr-001#1`

System MUST keep the user signed in.

Needs: impl, test
```

- a heading with the number and a short title
- the ID alone on a line, in backticks
- one statement with MUST
- a line `Needs:` that says what the requirement needs. It starts at the beginning of the line, because flashtrace ignores an
  indented one without a word

Success criteria that a test can check are written the same way, for example with `sc-001` and `Needs: test`. The others stay
plain text.

An ID is `KIND:GROUP/NAME#REVISION`. Each part starts with a letter, and a revision is one to three numbers with dots between
them.

flashtrace also reads IDs in code blocks and comments. So keep sample IDs out of your project, or hide the files that have
them with a file `.ignore`, which has the syntax of `.gitignore`.

## Tags

Code and tests carry a tag in a comment:

```rust
// [impl:login/fr-001#1]
fn keep_session() { /* ... */ }

// [test:login/fr-001#1]
#[test]
fn a_session_survives_a_reload() { /* ... */ }
```

Each ID is tagged once in the whole project. For what to tag in a project with Page Objects and fixtures, see
[Tagging Vitest and Playwright](../guides/tagging-vitest-and-playwright.md).

*Since 0.6.0*, tags in `.astro` files count. In the markup, only `<!-- [impl:...] -->` and exactly `{/* [impl:...] */}` are comments. Between the `---`,
write no `/*` in a string, such as `import.meta.glob('./posts/*.md')`: tags in the markup after it can be missed, and samples can become tags. See the
[known limitations of flashtrace](https://github.com/flashtrace/flashtrace/blob/v0.16.1/docs/known-limitations.md).

A tag proves that a test exists, not that it passes. For that, see [Test results](../verification/test-results.md).

## Revisions

When the meaning of a requirement changes, raise the number after `#`. The trace then lists the code and tests that were written
for the old revision. A typo or a clearer wording is no change of the meaning.

If the text changes and the revision does not, the trace stays green. [`specknit review`](../guides/changes.md#review-a-change)
shows such changes.

## Trace and lint

`specknit trace` runs flashtrace over the whole project and prints exactly what `flashtrace` prints. With `--feature`, the whole
project is still analyzed, but the report and the exit code cover one feature, and defects elsewhere are only counted.

`specknit lint` finds what flashtrace skips without a word:

| Rule | What it finds |
|---|---|
| `malformed-id`, `misplaced-id`, `missing-id` | An ID that is wrong, in the wrong place or absent |
| `malformed-keyword`, `empty-keyword` | A keyword such as `Needs:` that is broken, indented or empty |
| `malformed-forward` | A broken line that forwards a requirement to a design item |
| `missing-needs` | A requirement without `Needs:` |
| `sample-id` | A sample of a template that was left in |
| `wrong-group`, `group-collision`, `invalid-group` | Problems with groups |
| `decision-number`, `decision-status`, `replacement`, `broken-link`, `stack-table` | Problems in the [stack and the decisions](../guides/stack-and-decisions.md) |
| `broken-binding`, `dead-pattern` | *Since 0.4.0.* Problems in the [files bound to a requirement](../verification/gate.md#files-that-no-tag-reaches) |
| `broken-change`, `reused-id`, `unknown-history` | *Since 0.4.0.* Problems in the [history of requirements](../guides/history.md) |
