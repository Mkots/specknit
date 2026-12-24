# Implementation Plan: Detect stale reviews of scenarios

**Branch**: `024-scenario-review` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

The adapters of the test runners learn to return the source of a tagged test. `scenarios/` builds from it, the table and the
requirement a snapshot, stores it as `reviews.json` after a confirmation, and later compares it with a new one.

## Technical Context

**Language/Version**: Rust 1.100 or newer, edition 2024

**Primary Dependencies**: none new. `syn` and `proc-macro2` for Rust, `tree-sitter` for JavaScript, `sha2`

**Testing**: `cargo nextest run`. The confirmation is passed to the library as a function, because the command needs a
terminal

**Target Platform**: macOS for use, Linux in CI

**Project Type**: command-line tool with a library target

**Constraints**: offline, and no new syntax for flashtrace

**Scale/Scope**: one command, one setting, one file for each feature

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. It does not read `reviews.json` |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. What cannot be compared is unverifiable, with a reason |
| IV. The user's text is safe | Pass. `scenarios.md` is never changed |
| V. One binary, no scripts | Pass |
| VI. Small and personal | Pass. Requested in issue 58 |

## Decisions

### A snapshot, compared field by field

Short values are stored as they are and long ones as a hash. One hash of everything could not say what changed.

### The name is the key

Tables have no IDs, and most need none. If a name without an ID changes, the review is missing and the old record is listed,
because nobody can tell a new name from a new scenario. With an ID it is stale and the change is named.

### Tokens instead of lines

A formatter must not make a review stale. The source is compared as a sequence of tokens without comments. In JavaScript, the
end of each statement counts, because a line break after `return` changes the meaning.

### Independent of results

The runners are asked for their sources, not for reports. A review must not become stale because a report is missing.

### A setting of its own

If the first record switched the project over, all other reviews would silently lose their effect. The setting is outside of
the profiles, like the approvals: a weaker profile would be a way around it.

### The terminal, not standard input

The preview and the question go to `/dev/tty`, as for the password of `specknit approve`, so a pipe cannot answer. There is no
option that skips the question. Control characters are shown as escapes, so that a file cannot hide a part of itself.
A program can still simulate a terminal. What protects against that is a signature.

## Project Structure

### Source Code (repository root)

```text
src/runners/                 # TestSources::declaration
src/verify/declarations.rs   # the same for all configured runners
src/scenarios/review.rs      # the state
src/scenarios/snapshot.rs    # what a review is about, and the comparison
src/scenarios/record.rs      # reviews.json
src/scenarios/approve.rs     # selection, preview, confirmation
src/scenarios/               # evidence and report
src/config/                  # scenarios.require_current_review
tests/scenario_review.rs
```

**Structure Decision**: a part of `scenarios/`, on top of `runners/` and `trace/`.

## Complexity Tracking

No violations.
