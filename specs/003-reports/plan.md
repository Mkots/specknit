# Implementation Plan: Reports

**Branch**: `003-reports` | **Date**: 2026-12-22 | **Spec**: [spec.md](./spec.md)

## Summary

`lint`, `trace` and `verify` hand the report they computed to a new module, which appends to the files GitHub Actions
provides and renders an HTML file.

## Technical Context

**Language/Version**: Rust 1.89 or newer, edition 2024

**Primary Dependencies**: new: `minijinja` (HTML templates with automatic escaping), without its default features

**Testing**: `cargo nextest run`; the tests use plain files as destinations

**Target Platform**: macOS for use, Linux in CI

**Project Type**: command-line tool with a library target

**Constraints**: works offline; GitHub accepts at most 1 MiB of summary per step

**Scale/Scope**: three commands, three destinations

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. The output of `trace` is unchanged |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. An unwritable destination is never a clean result |
| IV. The user's text is safe | Pass. Only the file the user names is replaced |
| V. One binary, no scripts | Pass. The HTML templates are embedded |
| VI. Small and personal | Pass. Two outputs, no configuration |

## Decisions

### One trait for all destinations

A report that can be published adds a title, its key counts, its entries for the run summary and an HTML template. The
template gets the data that `--json` prints, so the HTML report needs no model of its own.

### Order

The report is printed first, then come the HTML file, the run summary and the step outputs. The summary can thus mention
an HTML file that could not be written, and the outputs agree with the exit code.

### Markdown

IDs, paths and test names are code spans whose fence is longer than any run of backticks inside. Messages are escaped
with backslashes. Line breaks become spaces, and each value is cut after 300 characters. With at most 20 entries of a
few values, a section stays far below GitHub's limit.

### HTML reports inside the project

flashtrace reads HTML files and finds tags in their comments. The templates write no comments, and escaped values cannot
open one, so a report adds no items. `verify` recognizes a report by its first lines, which name specknit as the
generator, and leaves it out when it compares ages.

## Project Structure

### Source Code (repository root)

```text
src/
├── publish.rs      # destinations, Markdown, HTML
├── lint.rs         # each of the three describes its report
├── trace.rs
├── verify.rs
└── cli.rs          # the two options

assets/reports/     # base.html and one template per command
tests/reports.rs
```

**Structure Decision**: The modules of the commands know what is worth showing, `src/publish.rs` knows how and where.

## Complexity Tracking

No violations.
