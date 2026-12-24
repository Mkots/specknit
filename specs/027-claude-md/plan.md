# Implementation Plan: Integration with CLAUDE.md

**Branch**: `027-claude-md` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

`init` treats the block between two HTML comments like an installed file, with its hash in the manifest.

## Technical Context

**Language/Version**: Rust 1.100 or newer, edition 2024

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Project Type**: command-line tool with a library target

**Constraints**: offline

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. The block defines no item |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. A block that stays old is named in a warning |
| IV. The user's text is safe | Pass. Only the block is written, and an edited one only with `--force` |
| V. One binary, no scripts | Pass |
| VI. Small and personal | Pass. Asked for in issue 48 |
| VII. Scope of responsibility | Pass. The block is a file in the project |

## Decisions

### Markers are HTML comments

Claude Code removes them before the model reads the file, and Markdown does not show them. Any other occurrence of a marker
makes the file ambiguous. Guessing which one counts could destroy text.

### The hash is a field of its own in the manifest

`files` has whole files, which `specknit check` expects to exist and to be unedited. `CLAUDE.md` is neither.

### Plain `init` does not update the block

The issue asks for that. An upgrade with `--claude-md` does it.

## Project Structure

### Source Code (repository root)

```text
assets/claude-md.md           # the block
src/scaffold/claude_md.rs     # finding and replacing it
tests/claude_md.rs
```

**Structure Decision**: A module next to the manifest.

## Complexity Tracking

No violations.
