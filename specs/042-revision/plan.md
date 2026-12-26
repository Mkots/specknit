# Implementation Plan: Changed requirements need a revision

**Branch**: `042-revision` | **Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

## Summary

`src/revision/` takes the edited requirements from the comparison of `src/review/` and leaves out what nothing is linked to and what a
person confirmed. The gate turns the rest into findings of a rule of the policy.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new. `similar` compares the lines, as for `specknit init --diff`

**Testing**: `cargo nextest run`

**Constraints**: offline. Only `bump` and `confirm` write, and only the file that they name

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. `specknit trace` stays green, only the gate fails |
| II. Traced requirements | Pass. `bump` never changes a tag |
| III. No silent failures | Pass. Without a base the report says that nothing was compared |
| IV. The user's text is safe | Pass. `bump` changes one ID, on request |
| V. One binary, no scripts | Pass |
| VI. Scope | Pass. Asked for in issue 101 |
| VII. Scope of responsibility | Pass |

## Decisions

### A confirmation is a file next to the document

It is part of the pull request, a reviewer sees it, and approvals can protect it, like `reviews.json`. It holds fingerprints of both texts, so it
ends with the next change. A comparison over a longer time follows the chain of confirmations.

### A person confirms on the terminal

This is what `specknit scenarios approve` does. An agent has no terminal, so it cannot confirm by accident.

### `--revision-base` beside `--base`

`--base` limits what is evaluated. A full evaluation needs something to compare with, too, so the texts have an option of their own.

### An error without a base in CI, if the rule is demanded

Otherwise a workflow that forgot the option would look clean. With the profile `local`, and in `basic`, the report has a line about it and
stays green: a person who just runs `specknit gate` need not know what to compare with.

### Free until something is linked

A text that no code and no test was made for proves nothing yet. Otherwise each edit of a draft would raise the revision.
Both sides count (issue 170): a branch that rewrites an open requirement and implements it at once shows its reviewers only an implementation.

## Project Structure

```text
src/revision/mod.rs       # what counts
src/revision/record.rs    # editorial.json
src/revision/confirm.rs, bump.rs, report.rs
src/gate/mod.rs           # the rule
docs/guides/revisions.md
tests/revision.rs
```

## Complexity Tracking

No violations.
