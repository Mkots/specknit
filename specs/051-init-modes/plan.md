# Implementation Plan: Modes of init

**Branch**: `051-init-modes` | **Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

## Summary

`src/scaffold/setup.rs` has the modes with their skills, policy and next steps. `init` stays a plan and its execution, so the preview shows a mode without
more code.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Constraints**: offline, and the text of the user stays

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Nothing about IDs or tags changes |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. A policy that is kept and skills beyond the mode are named |
| IV. The user's text is safe | Pass. `specknit.toml` changes only with a mode that the user names, and only the policy of the previous mode. `init` deletes nothing |
| V. One binary, no scripts | Pass |
| VI. Focused and simple | Pass. A mode is optional, and the smallest one leads to a first trace |
| VII. Scope of responsibility | Pass |

## Decisions

### `init` without a mode stays as it is

Projects and scripts rely on it, and a mode is one more word. So it installs everything, writes no `specknit.toml` and records no mode.

### Nothing is deleted

A smaller mode could remove skills that nobody edited. The user may still use them, and Git shows a deletion better if a person makes it. So `init` only names
them. The file itself is the record of that wish: it is updated while it exists.

### The settings are edited as text

A TOML writer would format the file again. `init` replaces only the value, whose place the parser knows, or adds a line at the top, where a key belongs to
no table.

### Each skill has the first mode that needs it

One list with a word for each skill cannot forget a skill, and each mode contains the smaller ones.

## Project Structure

```text
src/scaffold/setup.rs     # the modes, and the policy in specknit.toml
src/scaffold/skills.rs    # the first mode of each skill
src/scaffold/init.rs      # what a mode adds to the plan
src/scaffold/manifest.rs  # records the mode
tests/init_modes.rs
```

**Structure Decision**: part of `scaffold/`, whose plan and preview it uses.

## Complexity Tracking

No violations.
