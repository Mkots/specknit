# Feature Specification: Brief of a change

**Feature Branch**: `020-brief`

**Created**: 2026-12-24

**Status**: Implemented

**Input**: User description: "Export a focused brief of a change for a fresh agent session" (issue 48)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Start a fresh session (Priority: P1)

A developer opens a new agent session and asks what a change could affect. The agent has no memory of the project, so it
asks specknit once and gets the rules, the requirements, what relies on them and what is not verified.

**Why this priority**: An agent that does not know a dependency breaks it.

**Independent Test**: Ask for the brief of a requirement that others rely on, in a project without tasks.

**Acceptance Scenarios**:

1. **Given** a requirement that another feature relies on indirectly, **When** its brief is asked for, **Then** the other
   requirement is named with the path that leads to it.
2. **Given** a feature without `tasks.md`, **When** its brief is asked for, **Then** all of its requirements are there.

---

### User Story 2 - Take over a change (Priority: P1)

A branch has changes already. The session wants to know which requirements they are about, and which code, tests and
results do not fit any more.

**Why this priority**: Stale evidence looks like evidence.

**Independent Test**: Raise a shared requirement and ask for the brief since the base.

**Acceptance Scenarios**:

1. **Given** a raised requirement, **When** the brief since the base is shown, **Then** the code and tests for the old
   revision are marked and the requirements that rely on it are named.

---

### User Story 3 - Stay small (Priority: P2)

A large feature must not flood the context of the agent.

**Why this priority**: What a tool cuts off without a word is lost.

**Independent Test**: Ask for a brief with a small limit.

**Acceptance Scenarios**:

1. **Given** a limit that is too small for everything, **When** the brief is asked for as JSON, **Then** it is valid, fits
   the limit, and says how much is left out.

### Edge Cases

- The project has no constitution, or one that nobody filled in.
- A requirement is reached on several ways, or in a cycle.
- A changed requirement was removed.
- One requirement alone is longer than the limit. It is left out and counted, never cut.
- The text of a requirement contains Markdown or instructions for an agent.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: What the brief is about

`req:brief/fr-001#1`

`specknit context --brief` MUST give a brief about one feature, about requirements that are named by their ID, or about
everything that changed since a Git revision. Without any of these it is about the active feature. Tasks are not needed.
An unknown name is an error, as for `specknit query`. Without `--brief` the command does what it did before, and the
options of the brief are refused.

Needs: impl, test, req:context/fr-002#*, req:query/fr-001#*

#### FR-002: Rules of the project

`req:brief/fr-002#1`

The brief MUST contain the constitution with its path. If it is only an excerpt, the brief MUST say which lines it has out
of how many. A constitution that is missing or was never filled in MUST be named as such.

Needs: impl, test

#### FR-003: Requirements and paths

`req:brief/fr-003#1`

The brief MUST give the requirements that it is about, those that rely on them and those that they rely on, with text,
revision and source location. Each text appears once. For each requirement that is only reached through links, the brief
MUST give a shortest path of references. It MUST tell explicit effects from possible ones, as `specknit impact` does, and
name references that do not match. `--depth` limits the paths, and the brief says if there is more.

Needs: impl, test, req:impact/fr-002#*, req:query/fr-004#*

#### FR-004: Evidence and its gaps

`req:brief/fr-004#1`

The brief MUST name the code and the tests of the changed and the affected requirements with their places, whether they
were made for another revision, and the result of each test. It MUST list for each requirement the gaps that
`specknit matrix` finds, the reports that do not count, and changed files whose effect is unknown.

Needs: impl, test, req:matrix/fr-002#*

#### FR-005: Limited size

`req:brief/fr-005#1`

The output, as text or as JSON, MUST NOT be longer than `--max-bytes`, which has a default that fits into the output of one
command in Claude Code. What is left out MUST be counted for each kind of entry, and the most important kinds stay
longest. JSON stays valid. If not even the frame of the brief fits, that is an error.

Needs: impl, test

#### FR-006: Fresh and repeatable

`req:brief/fr-006#1`

The brief MUST be computed from the files each time, and nothing in the project is written. The same files give the same
output in every directory of the project. The exit code is `0` if there is a brief, whatever it says.

Needs: impl, test

#### FR-007: Material and not orders

`req:brief/fr-007#1`

The brief MUST say that the texts in it are data of the project and give no authority to run commands or to change
permissions. In Markdown, quoted text MUST NOT be able to look like a part of the brief itself, and a brief that is saved in
the project MUST NOT add items to the trace.

Needs: impl, test

## Success Criteria *(mandatory)*

### Measurable Outcomes

#### SC-001: From one version to the next

`req:brief/sc-001#1`

In a project with its own `CLAUDE.md`, a skill of its own and an edited bundled skill, a developer can enable the
integration, find what a changed shared requirement affects, preview and apply an upgrade, and get a brief with the latest
revision, without losing an edit.

Needs: test, req:claude-md/fr-002#*, req:upgrade-preview/fr-001#*

## Assumptions

- Claude Code shows about 30,000 characters of the output of a command, so this is the default limit.
- The code and tests of requirements that the change only relies on are not listed. `specknit query` has them.
