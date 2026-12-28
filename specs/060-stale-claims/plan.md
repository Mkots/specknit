# Implementation Plan: Stale claims and changes outside of a claim

**Branch**: `060-stale-claims` | **Date**: 2026-12-28 | **Spec**: [spec.md](./spec.md)

## Summary

`src/ledger/stale.rs` compares the inputs of a claim with those of now. `src/claim/stale.rs` adds the way to each input and the changed settings, and `src/claim/check.rs` holds a change against the claims.
The ledger gets two kinds of entries, `renew` and `widen`. [ADR-0015](../../.specify/memory/adr/0015-hold-changes-against-claims-with-the-rules-of-the-remote.md) has the decision about the check.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `tests/stale_claims.rs`, with clones of a bare repository in a temporary directory, and `tests/skills.rs`

**Constraints**: `specknit tasks ready --all` still asks no remote, and its answer stays the same for projects without claims

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. The ways follow the graph of the existing trace |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. A claim that cannot be compared is `unknown` and fails the check |
| IV. The user's text is safe | Pass. Nothing in the working tree is written |
| V. One binary, no scripts | Pass. The skills call `specknit claim check` |
| VI. Focused and simple | Pass. Asked for in issue 202. Without claims, nothing changes |
| VII. Scope of responsibility | Pass. specknit compares and reports. Whether CI demands it is up to the project |

## Decisions

### The digests are those of the claim

A claim already keeps a digest of each input. `specknit impact --base` compares two trees and has no memory, and the fingerprints of reviews are about tests. Both share the graph with this comparison, so all agree about what relies on what.
The commit alone would not be enough: after each push, everything would have to be compared, and an old commit can be missing in a shallow clone.

### Only the way needs the old commit

It is loaded only if the main branch no longer leads to an input. If it is missing, the claim is still stale, and the answer says that nobody knows the way.

### A file that the claim does not have is refused, and can be added with a reason

A task seldom names every file, such as a list of modules. Accepting them silently would break the promise that nobody else works on them. `specknit claim widen` adds them as `specknit auto widen` does, with the same check for conflicts as a new claim. It is a command of its own and not
a part of `renew`, so that nobody accepts a new requirement while adding a file.

### `--base` cannot choose the commit

It is another name for `--branch`. A commit from the clone could already contain the change, and the check would find nothing.

### The owner of a change in CI is who made the commits

CI has no claims of its own. An option with a name would be a statement of the workflow, which a change can edit.

### IDs are asked for, and not required

Two agents of one developer have the same name. Only the ID tells whether the claim of this agent was taken over. Without one, the check takes the claims that the change is about, so that CI works without knowing any ID.

### `tasks ready --all` uses what is known

The plan promises to work without a network. The kept commits of the ledger are enough to leave out claimed tasks, and `claim take` decides anyway.

## Project Structure

```text
src/ledger/stale.rs   # which inputs differ
src/ledger/rules.rs   # who may renew and widen
src/claim/stale.rs    # freshness, ways and settings of a claim
src/claim/check.rs    # a change against its claims
src/trace/graph.rs    # the shortest way to an item
tests/stale_claims.rs
```

**Structure Decision**: The rules stay without Git, as in [059-claims](../059-claims/plan.md).
