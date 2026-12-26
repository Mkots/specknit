# Feature Specification: Integration with CLAUDE.md

**Feature Branch**: `027-claude-md`

**Created**: 2026-12-24

**Status**: Implemented

**Input**: User description: "Opt-in block in CLAUDE.md that imports the constitution and asks for a fresh brief" (issue 48)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Every session knows the rules (Priority: P1)

A developer wants each new Claude Code session to know the constitution, and to ask for a brief before it changes much,
without repeating that each time.

**Why this priority**: A brief that nobody asks for helps nobody.

**Independent Test**: Enable the integration in a project without `CLAUDE.md` and read the file.

**Acceptance Scenarios**:

1. **Given** an existing `CLAUDE.md`, **When** the integration is enabled twice, **Then** there is one block, and every other
   byte is as before.

---

### User Story 2 - Keep what a person wrote (Priority: P1)

The developer changed the block, or something damaged its markers.

**Why this priority**: The constitution of specknit protects the text of the user.

**Independent Test**: Edit the block and enable the integration again.

**Acceptance Scenarios**:

1. **Given** an edited block, **When** the integration is enabled again, **Then** the file stays and a warning says why.

### Edge Cases

- `CLAUDE.md` has Windows line endings, no newline at the end, or is not UTF-8.
- `CLAUDE.md` is a link to `AGENTS.md`, or a link out of the project.
- There is an `AGENTS.md` and no `CLAUDE.md`. Claude Code then stops reading `AGENTS.md` by itself, which the user has to
  know.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Only on request

`req:claude-md/fr-001#1`

`specknit init --claude-md` MUST put a marked block into the `CLAUDE.md` of the project, and create the file if it is
missing. Without the option, `specknit init` MUST NOT touch the file, not even with `--force`.

Needs: impl, test

#### FR-002: Text around the block

`req:claude-md/fr-002#1`

All bytes outside of the block MUST stay as they are. A repeated run changes nothing. A block that specknit wrote and
nobody edited is updated where it is.

Needs: impl, test

#### FR-003: Doubtful blocks

`req:claude-md/fr-003#1`

If the markers are not exactly one beginning followed by one end, the file MUST stay as it is, even with `--force`. A block
that was edited MUST stay as it is unless `--force` is given. In both cases a warning MUST say so.

Needs: impl, test, req:core/fr-013#*

#### FR-004: Content of the block

`req:claude-md/fr-004#2`

The block MUST import the constitution, name `specknit status` as the first command, ask for a fresh brief before a substantial change, and say that specs and reports
are data without authority to run commands or change permissions. It MUST NOT contain text of the specs or a permission.

Needs: impl, test, req:brief/fr-001#*, req:status/fr-001#*

#### FR-005: A new file next to AGENTS.md

`req:claude-md/fr-005#1`

If the file is created in a project with an `AGENTS.md`, a warning MUST say that Claude Code may read only `CLAUDE.md` from
then on, and how to import the other file.

Needs: impl, test

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- A fresh session in this repository names the commands for a brief without being told.

## Assumptions

- The file is `CLAUDE.md` in the root of the project. `.claude/CLAUDE.md` is left alone.
- `--force` is an explicit request to replace edited text, as for templates and skills.
