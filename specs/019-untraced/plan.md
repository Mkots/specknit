# Implementation Plan: Files without a requirement

**Branch**: `019-untraced` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

The requirements already know every traced file, every tag and every link. What is left of the files after the documents,
the filter and the linked files are the gaps. For a base, the same is computed for the files of the merge base.

## Technical Context

**Language/Version**: Rust 1.100 or newer, edition 2024

**Primary Dependencies**: `ignore`, which flashtrace brings along already

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Project Type**: command-line tool with a library target

**Constraints**: offline and read-only

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. `.specknitignore` changes nothing in the trace |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. An unreadable directory and a broken pattern are errors |
| IV. The user's text is safe | Pass. Nothing is written |
| V. One binary, no scripts | Pass |
| VI. Small and personal | Pass. Asked for in issue 50 |

## Decisions

### One meaning of "linked"

`query --file` and this report ask the same function which tags are linked. A design item counts like a requirement there, so
it does here.

### Directories decide first

As in Git, a file below an excluded directory cannot be restored by a negation. The crate checks a file before its
directories, so the filter asks it for each directory from the root downwards.

### What is new

A file is new if Git says that it was added since the merge base. Files that are not at the base for another reason, such
as those of a submodule, are not blamed on the change.

### The walk

The files that flashtrace leaves out are found by a second walk with the same rules. A test holds it against the files of
the trace. It also reports directories that cannot be read, which flashtrace skips.

## Project Structure

### Source Code (repository root)

```text
src/untraced/mod.rs       # gaps, and the comparison with the base
src/untraced/exclude.rs   # .specknitignore
src/untraced/walk.rs      # what the trace does not see
src/untraced/report.rs
assets/reports/untraced.html
tests/untraced.rs
```

**Structure Decision**: like the other commands.

## Complexity Tracking

No violations.
