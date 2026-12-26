# Feature Specification: Files without a requirement

**Feature Branch**: `019-untraced`

**Created**: 2026-12-24

**Status**: Implemented

**Input**: User description: "Report source and test files that no requirement mentions, with .specknitignore and an opt-in check for CI" (issue 50)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Find what nobody asked for (Priority: P1)

A developer has a clean trace and wants to know which source and test files no requirement leads to. Some of them are fine,
such as a small entry point. Others implement a rule that was never written down.

**Why this priority**: The trace starts at the requirements, so it cannot show these files.

**Independent Test**: List the files of a project with a linked, an untagged and an unlinked file.

**Acceptance Scenarios**:

1. **Given** a file without a tag and one whose only tag fits no requirement, **When** the files are listed, **Then** both are
   named and told apart, and the second one with its tag and line.
2. **Given** generated code named in `.specknitignore`, **When** the files are listed, **Then** it is left out, and `trace` still
   reads its tags.

---

### User Story 2 - No new gaps in CI (Priority: P2)

A team has old files without a requirement and does not want more of them.

**Why this priority**: Without it, nobody can turn the check on in an existing project.

**Independent Test**: Edit an old file without a tag, add a new one, and remove the only requirement of a linked file.

**Acceptance Scenarios**:

1. **Given** these three changes, **When** they are compared strictly with the base, **Then** exactly the new file and the
   formerly linked one are named, and the exit code is `1`.
2. **Given** that the requirement is restored and the new file linked, **When** they are compared again, **Then** the exit code
   is `0`, and the list without a base still has the old file.

### Edge Cases

- A tag for an older revision of its requirement.
- A file that is new, staged, or untracked, and one that was deleted or renamed.
- A file that `.gitignore` or `.ignore` hides and that `.specknitignore` tries to restore.
- A pattern in `.specknitignore` that is not valid.
- A report that specknit wrote as HTML into the project.
- A directory that cannot be read.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Files that lead to no requirement

`req:untraced/fr-001#2`

`specknit untraced` MUST list the source and test files that flashtrace reads and that lead to no requirement, and tell apart
files without a tag and files with tags none of which fits a requirement. The latter are shown with their tags and lines.
One tag that fits, whatever its revision, makes a file linked. Documents, `specs/`, `.specify/`, `.claude/` and `specknit.toml` do not count.
`--path` limits the list to files and directories.

Needs: impl, test, req:query/fr-003#*

#### FR-002: An additional filter

`req:untraced/fr-002#1`

Files that match `.specknitignore` in the root of the project MUST be left out of this report, with the patterns, comments
and negation of a `.gitignore`. A negation can only restore what this file excludes. A pattern that is not valid is an error
with its line. No other command reads the file.

Needs: impl, test

#### FR-003: What was left out

`req:untraced/fr-003#1`

On request, the report MUST also name the files that flashtrace cannot read, with `--include-unsupported`, and the ignored
paths, with `--show-ignored`, each with the reason. They never count as inspected or as a gap.

Needs: impl, test

#### FR-004: Since a base

`req:untraced/fr-004#1`

With `--base`, the report MUST have only the gaps that the working tree adds to the merge base: new files, and files that lost
their last link, also if only the spec changed. A file that already had no link at the base is only counted. Uncommitted and
untracked files are included, deleted ones are not.

Needs: impl, test, req:review/fr-001#*

#### FR-005: Advice or gate

`req:untraced/fr-005#1`

The exit code MUST be `0` whatever is found, unless `--strict` or `untraced.strict` in `specknit.toml` asks for `1` if there is a
gap. If the files, the settings or the base cannot be read, it is `2`.

Needs: impl, test, req:config/fr-003#*

#### FR-006: Reports

`req:untraced/fr-006#1`

The text, `--json`, the HTML file and the report to GitHub Actions MUST have the same files in the same order, with paths from
the root of the project, and the number of files that were inspected, linked, untagged and unlinked. They say so if gaps
were found and do not fail the command.

Needs: impl, test

#### FR-007: Gaps in the convergence

`req:untraced/fr-007#1`

The skill that compares the code with the documents MUST look at these files and propose a link, a missing requirement or an
exclusion for each. It adds no tag that is not true and no exclusion without the user.

Needs: impl, test

### Key Entities

- **Gap**: a file that leads to no requirement, untagged or unlinked.
- **Linked file**: at least one of its tags fits a requirement or a design item, in any revision.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- CI of this repository refuses a pull request that adds a source file without a link.

## Assumptions

- A renamed file is a new one, as in `specknit review`.
- The numbers count files. They say nothing about which lines have a requirement.
- `trace` reports outdated and defective tags, so this report does not.
