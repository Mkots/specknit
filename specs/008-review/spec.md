# Feature Specification: Review of requirement changes

**Feature Branch**: `008-review`

**Created**: 2026-12-23

**Status**: Implemented

**Input**: User description: "Review requirement changes against a Git base" (issue 32, part of issue 29)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Notice a changed requirement (Priority: P1)

An agent changed the text of a requirement and left its revision alone. The trace is green, because the IDs still match.
The reviewer wants to see the change before the merge, together with the code and tests that may no longer fit.

**Why this priority**: It is the gap that the trace cannot close.

**Independent Test**: Change one sentence in the spec of the example and run `specknit review`.

**Acceptance Scenarios**:

1. **Given** a statement that changed at the same revision, **When** the reviewer runs `specknit review`, **Then** one
   entry shows both texts and the places of the linked code and tests.
2. **Given** the same change with a raised revision, **When** it runs, **Then** the linked code and tests are outdated.
3. **Given** a change of line breaks only, **When** it runs, **Then** it shows nothing.
4. **Given** a defect that was there before, **When** it runs, **Then** it does not mention the defect, and
   `specknit trace` still does.

---

### User Story 2 - Notice lost evidence (Priority: P1)

A change removed a test from the needs of a requirement, or the test itself. The reviewer wants to see that.

**Why this priority**: A shorter `Needs:` line turns a red trace green.

**Independent Test**: Remove a need and a tag from the example and run `specknit review`.

**Acceptance Scenarios**:

1. **Given** a removed test need, **When** the reviewer runs `specknit review`, **Then** it is named separately, and the
   test that is still there is shown as no longer needed.

### Edge Cases

- The base is not in the repository, or the checkout is shallow. The message says how to fetch it.
- The requirement moved to another file. It is the same requirement, with two places.
- The project is a subdirectory of the repository.
- The statement goes on after its first paragraph, which flashtrace does not read.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: What is compared

`req:review/fr-001#1`

`specknit review` MUST compare the files in the working tree, with uncommitted and untracked ones but without ignored
ones, with the merge base of `HEAD` and the revision given with `--base`, by default `origin/main`. If there is no
repository, base or merge base, it MUST exit with `2` and, where fetching helps, name the command for it.

Needs: impl, test

#### FR-002: Read-only and equal on both sides

`req:review/fr-002#1`

The review MUST NOT change the repository, its index or the project. The ignore rules of each side decide which of its
files are read, including those above the project. Every directory of the project gives the same result, with paths that
start at the root of the project.

Needs: impl, test

#### FR-003: Linked code and tests

`req:review/fr-003#2`

The evidence of a requirement MUST include the code and tests that it needs directly or through forwarding to design
items, also if the revisions do not match. The code and tests of other requirements that it relies on are theirs and MUST
NOT be included.

Needs: impl, test

#### FR-004: Kinds of change

`req:review/fr-004#1`

Requirements and design items MUST be matched by their ID without the revision, whatever their file. The review MUST
tell apart: added, removed, another revision, another title or statement at the same revision, and other needs only. For
each one it shows the old and the new version with their places. Differences in whitespace do not count, and a move alone
is no change.

Needs: impl, test

#### FR-005: State of the evidence

`req:review/fr-005#1`

For each piece of evidence the review MUST say whether it is linked, made for another revision, no longer needed or
removed, and whether its file changed. Removed needs are listed, and those for tests separately. Removed evidence of an
unchanged requirement is an entry of its own. What was missing in the base already is not mentioned.

Needs: impl, test

#### FR-006: Advice, not a verdict

`req:review/fr-006#1`

For each change the review MUST say what to decide or to check. Changes MUST NOT influence the exit code, which is `0`
when the comparison was possible. `--json` gives the same information.

Needs: impl, test

#### FR-007: Owners

`req:review/fr-007#1`

If the configuration enables CODEOWNERS, the review MUST name the owners of the changed requirements and of their
evidence.

Needs: impl, test

#### FR-008: Links to other requirements

`req:review/fr-008#1`

For each change the review MUST name the requirements that rely on it directly, with their references and whether these
still match. It MUST show a need that asks for another revision than before, unless it only follows the revision of the
requirement.

Needs: impl, test

### Key Entities

- **Base**: the commit where the work started, the merge base.
- **Evidence**: a tag in code or in a test that a requirement needs.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- For a merged pull request of this repository that changed a requirement, the review shows this change. For one that
  only refactored code it shows none.

## Assumptions

- `git` is installed. No other command needs it.
- Whether a new wording has a new meaning is a question for a person or an agent, not for specknit.
- A rename is a removed and an added file.
