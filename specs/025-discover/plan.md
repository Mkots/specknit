# Implementation Plan: Find the specification for a change

**Branch**: `025-discover` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

A skill for Claude Code that collects evidence with commands which exist already and compares the intent with the text of the
requirements.

## Technical Context

**Language/Version**: Markdown, embedded in the binary

**Primary Dependencies**: none new

**Testing**: `cargo nextest run` for the installation, the text and the commands. The judgement is evaluated by hand with a fixture

**Target Platform**: Claude Code

**Project Type**: command-line tool with a library target

**Constraints**: offline and read-only

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. Files that were left out are named, and exit code 2 stops the skill |
| IV. The user's text is safe | Pass. Nothing is written |
| V. One binary, no scripts | Pass |
| VI. Small and personal | Pass. Asked for in issue 53. No new command |

## Decisions

### No new command

`specknit untraced --base` leaves out files that had no link before, because they must not fail a check. Here they matter. So
the skill takes the changed files from `specknit impact --base` and passes those that still exist to `specknit untraced --path`.
A test runs exactly these commands on the fixture.

### The fixture

`tests/fixtures/discover/` is a small project with `auth` and `registration`, and `cases.md` with requests and expected
answers. It is hidden from the trace of this repository, like the other fixtures.

## Project Structure

### Source Code (repository root)

```text
assets/skills/specknit-discover/SKILL.md
src/scaffold/skills.rs
tests/discover.rs
tests/fixtures/discover/
```

**Structure Decision**: like the other skills.

## Complexity Tracking

No violations.
