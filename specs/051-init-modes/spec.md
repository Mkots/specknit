# Feature Specification: Modes of init

**Feature Branch**: `051-init-modes`

**Created**: 2026-12-26

**Status**: Implemented

**Input**: User description: "Choose with `specknit init` how much of specknit a project uses" (issue 116)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Start with little (Priority: P1)

A developer only wants to know which requirements have code and tests. They do not want to learn about policies, edge cases and reviews first.

**Why this priority**: Everything at once looks like bureaucracy, and people stop before the first result.

**Independent Test**: Run `specknit init --minimal`, write one requirement with code and a test, and run `specknit trace`.

**Acceptance Scenarios**:

1. **Given** an empty directory, **When** the developer runs `specknit init --minimal`, **Then** only the skills from the spec to the code are
   there, and the next step names nothing else.
2. **Given** a minimal project with a requirement, its code and its test, **When** they run `specknit trace`, **Then** it passes without scenarios,
   edge cases or reviews.

---

### User Story 2 - Take more later (Priority: P1)

The project grows, and the team wants the gate to demand more. What they wrote until then stays.

**Why this priority**: A mode that cannot be left would be a decision for ever, on the first day.

**Independent Test**: Edit a skill and the settings, change from each mode to each other one, and compare.

**Acceptance Scenarios**:

1. **Given** a minimal project with an edited skill, **When** the team runs `specknit init --standard`, **Then** the missing skills are added, the policy
   is raised, and the edited skill is unchanged.
2. **Given** a project with a policy that a person wrote, **When** they choose a mode, **Then** the policy stays, and the output says which one the mode
   goes with.

### Edge Cases

- `specknit.toml` exists without a policy, with a table, or cannot be read.
- A strict project becomes a minimal one.
- Somebody deletes a skill that the mode does not have.
- The project was set up before there were modes.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Choose a mode

`req:init-modes/fr-001#1`

`specknit init` MUST accept one of `--minimal`, `--standard`, `--strict` and `--existing`. Without any of them, in a project that has no
mode, it does what it did before there were modes: it installs every skill and writes no settings.

Needs: impl, test

#### FR-002: Skills of a mode

`req:init-modes/fr-002#1`

`--minimal` MUST install the skills that lead from an idea to traced code. `--standard` adds those for the principles and for checks of the documents and
the code. `--strict` installs all. `--existing`, for a project whose code was there before its requirements, has those of `--standard`.

Needs: impl, test

#### FR-003: The mode stays

`req:init-modes/fr-003#1`

The mode MUST be recorded in `.specify/specknit.json`, and `specknit init` without a mode keeps it.

Needs: impl, test, req:core/fr-013#*

#### FR-004: Policy of a mode

`req:init-modes/fr-004#1`

When a mode is chosen, `specknit.toml` MUST get its policy: `basic` for `--minimal` and `--existing`, `standard` and `strict` for those of the same name.
A missing file is created, and a file without a policy gets the line at its top. If the file cannot be read, `init` MUST stop before it
changes something.

Needs: impl, test, req:policy/fr-001#*

#### FR-005: Change of the mode

`req:init-modes/fr-005#1`

A change of the mode MUST add what is missing and MUST NOT delete a file. In `specknit.toml` it changes only the policy, and only if that is the name
of the policy of the previous mode. Any other policy stays, also with `--force`, and a warning names the one of the new mode. Skills that the new mode does
not have are named. They are updated as long as they are there, and do not come back after somebody deleted them.

Needs: impl, test, req:core/fr-013#*, req:core/fr-014#*

#### FR-006: Next steps of a mode

`req:init-modes/fr-006#1`

After `init`, the output MUST name the next steps of the mode, and no skill or concept that the mode leaves out.

Needs: impl, test

#### FR-007: Preview of a mode

`req:init-modes/fr-007#1`

`--dry-run` and `--diff` MUST show what a mode would do, including the change of `specknit.toml`, and change nothing.

Needs: impl, test, req:upgrade-preview/fr-001#*, req:upgrade-preview/fr-003#*

#### FR-008: From init to a result

`req:init-modes/fr-008#1`

In a project of each mode, `specknit trace` and `specknit gate` MUST work without further settings, except for the results of tests. With `--minimal` and
`--existing`, both pass without scenarios, edge cases and reviews.

Needs: test

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- The quick starts in the README and on the website need only the skills of `--minimal`.

## Assumptions

- The document templates and the constitution are installed in every mode. The commands use them, and nobody has to read them.
- After `init`, the policy belongs to the project. The mode only says where it started.
- What `--existing` records about old code is part of issue 115.
