# ADR-0008 — Record what became of requirements in a file of each feature

**Status** Accepted

**Date** 2026-12-26

**Scope** The history of requirements: `review`, `query`, `lint` and `baseline`

**Supersedes** None

## Context

An ID survives a new text, but not a split, a merge or a move to another feature. Then `specknit review` shows one removal and some
additions, and nobody can look up where the old requirement went ([issue 118](https://github.com/Mkots/specknit/issues/118)). In this
repository, three requirements about the runners were replaced, and a sentence in a specification was the only trace of it.

The constitution forbids ID or tag syntax of our own, and `flashtrace` has to keep its verdict. A record must not become a way to pass on
evidence that nobody looked at.

## Decision

A feature can have a `changes.toml` next to its `spec.md`. Each entry names the old and the new requirements with their revisions, and one of six
types. It may be about requirements of other features. Only commands without a verdict about code and tests read it, and `specknit lint`.

A deprecated requirement stays in force. It needs its code and tests until another record ends it.

## Alternatives

- **One file for the project.** The whole history is in one place, but all teams edit it, and it conflicts in each merge. `specknit query` shows
  the history over all files anyway.
- **Lines in `spec.md`**, such as `Replaced by:`. The old requirement would have to stay in the document, where its ID is an item that needs
  code. Without its ID, the line would be prose that nothing checks.
- **Guess from the texts.** A similar text is a hint and no decision, and a merge has no similar text.
- **A deprecated requirement needs no code.** `flashtrace` would still demand it, so the verdicts would differ. While users have the behaviour,
  it has to work.
- **Pass reviews on after a move.** The text can be the same while the test is another one. Tagging again is little work.

## Consequences

- Nobody has to record anything, and nothing says that a record is missing.
- `specknit lint` needs the Git history to know whether an old ID existed. Without it there is a warning.
- A requirement that was added and split on a branch that is squashed never existed on `main`, so its record becomes an error there.
- If a feature is deleted, its records have to move to another one.
- Look at this again if a project wants to demand a record for each removal. That would be a rule of the policy.

## Related requirements

The file is specified in [specs/053-lifecycle](../../../specs/053-lifecycle/spec.md). The private table of `req:baseline/fr-005` follows the same rules.

## References

- [ADR-0007](0007-bind-files-to-requirements-in-a-file-of-each-feature.md), which has a file for each feature for the same reasons
- [History of requirements](../../../docs/guides/history.md)
