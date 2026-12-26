# Implementation Plan: What a change of a file means

**Branch**: `044-impact-inputs` | **Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

## Summary

`impact::Settings` holds the table `[impact]` and gives each file a kind. The selection, the plan and the impact ask it instead of looking
at the extension.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Constraints**: offline

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Nothing about the trace changes |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. A page of an application no longer passes as documentation |
| IV. The user's text is safe | Pass. Nothing is written |
| V. One binary, no scripts | Pass |
| VI. Small and personal | Pass. Asked for in issue 104 |
| VII. Scope of responsibility | Pass. The project says what its files are |

## Decisions

### The default selects more than before

Markdown in a package counts, except for well-known names. The other default, documentation unless declared, keeps the mistake for
everyone who does not know about the setting.

### A table of its own, next to `scenarios.inputs`

`[[scenarios.inputs]]` is a relation: these files rely on those. A review of a test and the age of its results need exactly that. `[impact]` says
what a file is, without naming who uses it. One concept for both would need a fake left side for every global input.

### Not part of a profile

A change means the same locally and in CI. Otherwise both would select different tests.

### `untraced` has another question

It asks whether a file could carry a tag. Markdown cannot, so a page would be a gap that nobody can close. It keeps the rule by
extension, and `.specknitignore` stays the only way to leave out more.

## Project Structure

```text
src/impact/settings.rs   # the kinds of files
src/config/              # the table [impact]
src/affected/mod.rs      # the selection and its reasons
src/test_plan/           # the same for the plan
tests/affected.rs
```

**Structure Decision**: in `impact/`, which `affected` and `test_plan` use already.

## Complexity Tracking

No violations.
