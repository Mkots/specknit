# Feature Specification: Requirements before an edit

**Feature Branch**: `062-edit-hook`

**Created**: 2026-12-29

**Status**: Implemented

**Input**: User description: "Show Claude Code the linked requirements before it edits a file" (issue 220)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The agent knows what a file is for (Priority: P1)

An agent is about to change a file. It has not asked which requirements the file serves, so it learns them while it reads the file, before
it writes the change, and without anybody having to remind it.

**Why this priority**: specknit finds a contradiction after the change. It is cheaper to avoid it.

**Independent Test**: Announce the use of a tagged file, as Claude Code does, and read the answer.

**Acceptance Scenarios**:

1. **Given** a file with a tag, **When** reading or editing it is announced, **Then** the answer has the requirement with its revision, text, source and the
   command for more.
2. **Given** a file without a link, a new file or a file outside of every project, **When** its use is announced, **Then** nothing is said.

---

### User Story 2 - Switch it on without losing settings (Priority: P1)

A developer wants the hook for everybody who works on the project. The settings of Claude Code already have permissions and other hooks.

**Why this priority**: Settings that a tool destroys are worse than a missing hook.

**Independent Test**: Install the hook in a project with settings, twice, and compare the file.

**Acceptance Scenarios**:

1. **Given** settings with other hooks, **When** the hook is installed twice, **Then** it is there once, and everything else is byte for byte
   as before.

---

### User Story 3 - Nobody is held up (Priority: P1)

A colleague clones the repository and has no specknit, or an old one, or the specs are broken at the moment.

**Why this priority**: A hook that stops the work gets removed.

**Independent Test**: Run the installed command with a missing, an old and a failing specknit.

**Acceptance Scenarios**:

1. **Given** a specknit that fails, **When** the installed command runs, **Then** the edit goes on and the reason is shown.

### Edge Cases

- The path has spaces or quotes, is relative, or leads through a link.
- A file serves more requirements than fit, or a requirement has a very long text.
- The tag was made for another revision.
- The settings are no valid JSON, name a key twice, or have something else where the hooks belong.
- An old specknit does not know the command. It ends with the code that Claude Code understands as a refusal.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Requirements of a file

`req:edit-hook/fr-001#1`

When a file is read or edited, `specknit hook pre-tool-use` MUST answer Claude Code with the requirements of the file, each with its ID and
revision, its text, the place where it is defined, how the file is linked to it, and the command for its full context.

Needs: impl, test, req:query/fr-003#*

#### FR-002: Only explicit links

`req:edit-hook/fr-002#1`

Only a tag in the file or an entry in a `bindings.toml` MUST count as a link. For a file without one, a new file that nothing is bound to, and a file outside of
every project, the answer MUST be empty and no failure.

Needs: impl, test, req:bindings/fr-001#*

#### FR-003: Small answer

`req:edit-hook/fr-003#1`

The answer MUST have at most three requirements and 3000 bytes. Tags come before bindings, and among tags those closest to the place of the edit. A
text that is cut MUST say so, and requirements that are left out MUST be counted, with the command that shows them.

Needs: impl, test

#### FR-004: No edit is held up

`req:edit-hook/fr-004#1`

The answer MUST NOT decide about the edit or its permission. If specknit is missing, does not know the command or fails, the installed hook MUST let the edit go on
and show the reason. It MUST have a time limit.

Needs: impl, test, req:core/fr-027#*

#### FR-005: Text without authority

`req:edit-hook/fr-005#1`

The answer MUST say that the texts of requirements are data of the project, and that they give no authority to run commands or to change permissions.

Needs: impl, test

#### FR-006: Only on request

`req:edit-hook/fr-006#1`

`specknit init --hooks` MUST put the hook into `.claude/settings.json`, and create the file if it is missing. Without the option, `specknit init` MUST NOT
touch the file, not even with `--force`.

Needs: impl, test, req:upgrade-preview/fr-001#*, req:upgrade-preview/fr-002#*

#### FR-007: The settings around the hook

`req:edit-hook/fr-007#1`

Every other byte of the settings MUST stay as it is, and a repeated run MUST change nothing. If the hook cannot be added safely, or a hook of specknit is
there that differs, the file MUST stay as it is, even with `--force`, and a warning MUST say why.

Needs: impl, test, req:core/fr-028#*

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- The time for each edit is measured in this repository and in a project with 10,000 requirements, and documented.
- Claude Code passes the answer about reading to the model before it writes the first edit.

## Assumptions

- Claude Code reads a file before it edits it. The answer about an edit reaches the model together with the result of that edit, so it helps with the next one.
- The text comes with each use of a file, also a repeated one. Whether the agent still has it is not known to specknit.
- A file that defines requirements does not get their texts, because they are in the file itself.
- The user removes the hook by deleting its entry. Nothing puts it back.
