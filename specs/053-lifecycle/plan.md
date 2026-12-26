# Implementation Plan: The history of requirements

**Branch**: `053-lifecycle` | **Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

## Summary

`src/lifecycle/` has the model of a change and reads the `changes.toml` of all features. `review` puts the changes of a record together, `query`
follows the records in both directions, and `lint` finds broken ones. `src/baseline/` uses the same model for its private table.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Constraints**: offline. No command writes the file

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. The IDs are strings in TOML, which are no items. A test compares the verdicts |
| II. Traced requirements | Pass. A successor needs its own tags |
| III. No silent failures | Pass. Broken records are errors, and a history that cannot be read is a warning |
| IV. The user's text is safe | Pass. The file is only read |
| V. One binary, no scripts | Pass |
| VI. Focused and simple | Pass. Asked for in issue 118. The first case is `specs/006-runners/changes.toml`. Since issue 164 the gate demands it in CI, which a project can switch off |
| VII. Scope of responsibility | Pass |

## Decisions

### A file for each feature, and deprecated requirements stay in force

See the decision [Record what became of requirements in a file of each feature](../../.specify/memory/adr/0008-record-what-became-of-requirements-in-a-file-of-each.md).

### Only the gate reads the file, and only about what is gone

The easiest way to be sure that nothing is inherited. `verify`, `matrix` and `trace` do not know the records, and `gate` only looks for those of
requirements that do not exist any more. `status`, `impact` and
`context` use the same comparison as `review` and still show single changes.

### A rule of the policy that `basic` has, too

See the proposal [Demand a record for each removed requirement in CI](../../.specify/memory/adr/0011-demand-a-record-for-each-removed-requirement-in-ci.md).
A rule can be switched off, and `policy diff` shows that as weaker without another entry. An exemption for a single requirement makes no sense, because its record
is as much work.

### Without a base, `basic` only says so

Without a base nobody knows what was removed. `standard` and `strict` demand one in CI already, for changed texts. An error for `basic` would break each
workflow that runs the full gate on `main` without a base, so it is one only if the project named the rule.

### The gate checks the end of a record, not its past

It checks that the record is about the revision of the base or a later one, and that its successors exist or are ended. Otherwise a typo would be
enough to pass. Whether the old requirement existed at the recorded revision needs the whole history, and stays with the lint.

### No approval of its own

A deleted file has nothing to sign, but its record is in a file that is there. Whoever protects `specs/**` gets a signature for each removal.

### A word of its own for a change that only removes

`NO IMPACT` would be wrong, and `PASS` would claim that requirements were evaluated. So `evaluation` has the new value `only_removed`. A program that
knows only the older ones still has `verdict`.

### `changes` in the JSON of the review stays as it was

Programs read it. The records are a new list next to it, with the IDs of the entries that belong together.

### Git decides whether a requirement existed

A list of all old IDs would have to be maintained. `git log -G` finds the versions of documents in which one came or went, in one call for up to 1,000 IDs, and only if
there are records. A shallow clone cannot tell, so the lint warns, which fails with `fail_on = "warning"`.

### Four words for the relations of the issue

`supersedes` and `replaced_by`, or `split_from` and `split`, are the same relation from two sides. A record has both sides, so it needs one word.
`moved` is a type of its own, because it says that the meaning is the same.

### The words of the baseline stay

Its table says `removed` and `renamed`. Existing files stay readable, and the words mean `withdrawn` and `moved` of the shared model.

## Project Structure

```text
src/lifecycle/mod.rs     # the model, its rules, the file, the way through the records
src/baseline/decisions.rs
src/review/recorded.rs   # which changes are one
src/query/               # history, and IDs that are gone
src/lint/changes.rs      # broken records
src/gate/removed.rs      # requirements that are gone
src/git.rs               # IDs that the history has
docs/guides/history.md
tests/lifecycle.rs
tests/removed.rs
```

## Complexity Tracking

No violations.
