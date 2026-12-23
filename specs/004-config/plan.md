# Implementation Plan: Project Configuration

**Branch**: `004-config` | **Date**: 2026-12-23 | **Spec**: [spec.md](./spec.md)

## Summary

A new module reads `specknit.toml` and resolves it, for one profile, to a plain value with the effective settings. The
command line passes these to the commands.

## Technical Context

**Language/Version**: Rust 1.89 or newer, edition 2024

**Primary Dependencies**: new: `toml` (parser with serde support), without its default features

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Project Type**: command-line tool with a library target

**Constraints**: nothing changes for a project without the file

**Scale/Scope**: two profiles, two settings

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. No setting changes the trace |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. Unknown keys are errors |
| IV. The user's text is safe | Pass. The file is only read |
| V. One binary, no scripts | Pass |
| VI. Small and personal | Pass. Only the settings of issue 17 |

## Decisions

### Layers of optional values

The shared configuration and each profile have the same shape, in which every value is optional. Resolving takes the
first value that is set. A new setting is one field in the shape and one in the result.

### Unknown keys

serde refuses them for the whole file, so a mistake in the CI profile already shows up locally.

### Root of the project

`.specify/` keeps deciding where the root is. Only without it does `specknit.toml` mark the root, so that a tree that
`specknit init` never touched behaves the same in its subdirectories.

### Errors

A broken configuration takes the path of any other error of a command: exit code `2`, and a record in the destinations
that the options name. The configuration itself cannot name any, because it could not be read.

## Project Structure

### Source Code (repository root)

```text
src/
├── config.rs       # shape of the file, profiles, effective settings
├── project.rs      # root of the project
├── lint.rs         # threshold
├── check.rs        # shows the settings
└── cli.rs          # --profile, --no-github-actions

specknit.toml       # specknit's own policy
tests/config.rs
```

**Structure Decision**: `src/config.rs` is the only module that knows the file. The others get resolved values.

## Complexity Tracking

No violations.
