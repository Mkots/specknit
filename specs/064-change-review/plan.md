# Implementation Plan: Signed independent review of a change

**Branch**: `064-change-review` | **Date**: 2026-12-29 | **Spec**: [spec.md](./spec.md)

## Summary

`src/change_review/` finds out what a change is, who made it and which verdicts about it count. `specknit review accept`, `reject` and `check` use it, and so does the gate. SSH signatures move from `src/remote/` to `src/ssh/`, because they need no network.
[ADR-0019](../../.specify/memory/adr/0019-sign-the-verdict-about-a-change-in-a-file-of-the-change.md) has the decision.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new. `git` 2.35 for merges, and `ssh-keygen`, as for signed claims

**Testing**: `tests/change_review.rs`, with keys and repositories in a temporary directory

**Constraints**: Projects without `coordination.reviews` get the same result from the gate. Only with a trusted base, Git is asked once more for the settings there

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Records are JSON, which flashtrace does not read |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. Each verdict that does not count is shown with its reason. An incomplete history is an error |
| IV. The user's text is safe | Pass. Only records are written |
| V. One binary, no scripts | Pass. `git` and `ssh-keygen` are needed already for signed claims |
| VI. Focused and simple | Pass. Asked for in issue 207, and optional |
| VII. Scope of responsibility | Pass. The key and the context of a reviewer are up to the environment, and the report says so |

## Decisions

### The gate compares commits, not the working tree

Only a commit has an author. A file that is not committed and needs a review is therefore a finding of its own.

### The requirements are those behind the changed files

All requirements of the project would end a review with every new sentence in any specification. The requirements of a changed file and what they rely on are what a reviewer had to compare the change with. They are read from the working tree, which has what the branch took over from the main branch.

### A merge counts if it is more than a merge

`git log --remerge-diff` shows what a merge has beyond the automatic result. So the merge commit that a forge makes for CI has no author, and a conflict that somebody resolved has one.

### The settings are compared as data

A digest of the text would change with each comment, and one of the effective settings with each version of specknit.

## Project Structure

```text
src/ssh/                     # signatures of commits, from src/remote, and of texts
src/change_review/           # the change, its authors, the records and the verdict
src/config/                  # coordination.agents and coordination.reviews
src/policy_diff/settings.rs  # what is weaker
src/gate/reviews.rs          # from the answer to findings
tests/change_review.rs
docs/guides/review-of-a-change.md
```
