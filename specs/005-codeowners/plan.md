# Implementation Plan: Code Owners in Reports

**Branch**: `005-codeowners` | **Date**: 2026-12-23 | **Spec**: [spec.md](./spec.md)

## Summary

A new module reads `CODEOWNERS` in the syntax of the selected platform and answers one question: who owns this path. The
commands attach the answer to their findings before the report is printed and published.

## Technical Context

**Language/Version**: Rust 1.89 or newer, edition 2024

**Primary Dependencies**: none new. Patterns become regular expressions (`regex`)

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Project Type**: command-line tool with a library target

**Constraints**: offline, and nothing changes while the setting is off

**Scale/Scope**: two dialects, three commands

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. What `trace` prints stays flashtrace's output, and owners appear in the HTML report only |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. Lines that are ignored are reported |
| IV. The user's text is safe | Pass. The file is only read |
| V. One binary, no scripts | Pass |
| VI. Small and personal | Pass. No accounts, approvals or team members |

## Decisions

### Own matchers

The dialects look alike and differ in detail: `/docs/**` covers all levels on GitHub and one on GitLab, and `docs` covers
a directory on GitHub only. Each dialect translates its patterns to a regular expression. A gitignore library would
accept what GitHub refuses and has no GitLab mode.

### Sources for the rules

GitHub: the documentation. GitLab: the documentation, and its public implementation where the documentation is silent,
such as for exclusions that come before a rule and for malformed headings.

### Strictness

Each dialect does what its platform does: GitHub skips a line with any mistake, GitLab ignores the broken owner and keeps
the rest of the line.

### Links

A `CODEOWNERS` link that leads out of the repository is not followed, because the platforms would not follow it either.

## Project Structure

### Source Code (repository root)

```text
src/
├── codeowners.rs   # find, parse and match
├── config.rs       # the settings
├── project.rs      # root of the repository
├── lint.rs, trace.rs, verify.rs   # attach owners to findings
└── cli.rs          # loads the file and prints its problems

assets/reports/     # owners.html is shared by the three reports
tests/codeowners.rs
```

**Structure Decision**: `src/codeowners.rs` is the only module that knows the dialects.

## Complexity Tracking

No violations.
