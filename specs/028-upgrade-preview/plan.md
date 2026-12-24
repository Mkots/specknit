# Implementation Plan: Preview of an upgrade

**Branch**: `028-upgrade-preview` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

`init` is split into a plan, which reads and decides, and its execution. A preview stops after the plan.

## Technical Context

**Language/Version**: Rust 1.100 or newer, edition 2024

**Primary Dependencies**: `similar` for the differences, without further dependencies

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Project Type**: command-line tool with a library target

**Constraints**: offline

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Nothing about tracing changes |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. Files that are not updated are named, and their differences can be seen |
| IV. The user's text is safe | Pass. A preview writes nothing |
| V. One binary, no scripts | Pass |
| VI. Small and personal | Pass. Asked for in issue 48 |
| VII. Scope of responsibility | Pass. Only files in the project are compared |

## Decisions

### One plan for both

A preview with a logic of its own would be wrong sooner or later.

### `--diff` is a preview by itself

Somebody who asks for differences wants to look first. `--dry-run --diff` is the same.

### The manifest is listed without differences

They would only be hashes.

## Project Structure

### Source Code (repository root)

```text
src/scaffold/init.rs          # plan and execution
src/scaffold/preview.rs       # differences
tests/upgrade_preview.rs
```

**Structure Decision**: Next to the command that it previews.

## Complexity Tracking

No violations.
