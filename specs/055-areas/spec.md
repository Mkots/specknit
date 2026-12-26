# Feature Specification: Areas of the product

**Feature Branch**: `055-areas`

**Created**: 2026-12-26

**Status**: Implemented

**Input**: User description: "Divide specknit into Core, Delivery and Migration, and stabilize Core first" (issue 123)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Find the commands that matter (Priority: P1)

A developer only wants to know which tests are stale. The help lists more than 20 commands, and most of them are about
planning work or about the rewrite of an application. The developer sees which commands check a project, and leaves the rest
for later.

**Why this priority**: The number of commands is the first thing that puts people off.

**Independent Test**: Run `specknit --help` and read only the first group.

**Acceptance Scenarios**:

1. **Given** an installed specknit, **When** the developer runs `specknit --help`, **Then** the commands are in the groups
   Core, Delivery and Migration, in this order, and each group says what it is for.

---

### User Story 2 - Add a command (Priority: P2)

A contributor adds a command and forgets to say what it belongs to. The tests name the command.

**Why this priority**: Without it, the groups are wrong after a few releases.

**Independent Test**: Take a command out of its area, and run the tests.

**Acceptance Scenarios**:

1. **Given** a command without an area, **When** the tests run, **Then** they fail and name it.

### Edge Cases

- A command has no area. The help still shows it, in a group of its own, because a hidden command is worse than one in the
  wrong place.
- The output is not a terminal. The help has no escape sequences.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Help in areas

`req:areas/fr-001#1`

`specknit --help` and `specknit help` MUST list the commands under Core, Delivery and Migration, in this order, each with one
line on what the area is for. A command without an area MUST still be listed, apart from the others.

Needs: impl, test

#### FR-002: One area for each command

`req:areas/fr-002#1`

Every command MUST belong to exactly one area, and an area MUST NOT name a command that does not exist.

Needs: impl, test, req:areas/fr-001#*

#### FR-003: The same areas in the documentation

`req:areas/fr-003#2`

The list of commands in the documentation, `docs/reference/commands.md`, MUST have each command in the area where the help shows it.

Needs: test, req:areas/fr-002#*

#### FR-004: Core without the skills

`req:areas/fr-004#1`

`lint`, `trace`, `verify` and `gate` MUST work in a project that has neither `.specify/` nor `.claude/`, with documents written by hand.
The documentation MUST have a guide for that, and the files that it shows MUST pass these commands. There is nothing to implement, because
no command asks for the skills, so there is only a test.

Needs: test

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- Somebody who does not know specknit can tell from the help which commands are needed to check a project.

## Assumptions

- The areas are for people. Names, options, output and exit codes of the commands do not change.
- What is promised for each area is a rule for the maintainers and is in CONTRIBUTING.md.
