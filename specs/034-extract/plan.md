# Implementation Plan: Requirements of an existing application

**Branch**: `034-extract` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

A skill reads the application. `specknit extract` holds its two private tables against the requirements.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Constraints**: offline

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. IDs in the tables are cells, so flashtrace sees no items |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. What nobody recorded is named, and the output says what it cannot know |
| IV. The user's text is safe | Pass. `setup` only creates files |
| V. One binary, no scripts | Pass. The skill calls `specknit` only |
| VI. Small and personal | Pass. Asked for in issue 80 |
| VII. Scope of responsibility | Pass. The application is material, and nothing of it is run |

## Decisions

### Tables like `edges.md`

The parser of tables exists, and people already know the columns for decisions. The fingerprint is that of `specknit edges`, so an
approval is about one text.

### One line for each requirement

Several lines for one requirement would need several decisions. The basis is the weakest one that the text relies on.

### No verdict on completeness

The inventory is written by the same reader who can overlook something. So the command counts and never says that it is complete.

## Project Structure

```text
assets/skills/specknit-extract/SKILL.md
assets/templates/evidence-template.md
assets/templates/inventory-template.md
src/extract/mod.rs
src/extract/ledger.rs    # the tables
src/extract/report.rs
tests/extract.rs
tests/fixtures/rewrite/
```

## Complexity Tracking

No violations.
