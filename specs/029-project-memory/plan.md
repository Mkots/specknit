# Implementation Plan: Technology stack and decisions

**Branch**: `029-project-memory` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

A new module reads the two kinds of documents and the links in them. Everything else asks it: two commands, the context, the
brief, the query and the linter. The skills use the commands.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Project Type**: command-line tool with a library target

**Constraints**: offline, no YAML, no new syntax for flashtrace

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. The records have no items, and the linter reports one that slips in |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. What cannot be read is a finding, and what is not selected is counted |
| IV. The user's text is safe | Pass. Commands only create files, and only on request |
| V. One binary, no scripts | Pass. Templates and skills are embedded |
| VI. Small and personal | Pass. Asked for in issue 66. There is no command to accept a decision |
| VII. Scope of responsibility | Pass. Evidence outside of the repository is a link and is not looked at |

## Decisions

### Words in the evidence instead of versions

`stack.md` must not repeat a version, but a session wants to know it. If the label of a link is a word in backticks, the line of
the target with that word is shown, such as `rust-version` in `Cargo.toml`. A line number would point elsewhere after the next
edit. A word that is gone is a finding, which also tells that the entry is outdated.

### Fields as bold words

The status, date and scope are paragraphs that start with a bold word, as in issue 66. They are looked for above the first
section only, so that the text of a decision can use the same words.

### Findings in `lint`

Broken links in the records are the same kind of problem as malformed IDs: something is skipped without a word. So there is no
second command to run in CI.

### Selection without a closure

Documents of the feature, IDs and files select the first records. From there the way goes once over the table of the stack, in
both directions, and to the successors. A longer way would bring in most of a small project.

### One lock

`adr new` takes the lock of `feature new`, which every project ignores in Git already.

## Project Structure

### Source Code (repository root)

```text
src/memory/mod.rs         # paths
src/memory/links.rs       # links, headings and what they lead to
src/memory/stack.rs       # `specknit stack`
src/memory/adr.rs         # one record
src/memory/register.rs    # all records, `specknit adr`
src/memory/relevant.rs    # what belongs to a piece of work
src/lint/memory.rs        # findings
tests/memory.rs
```

**Structure Decision**: A directory of its own, because five commands use it.

## Complexity Tracking

No violations.
