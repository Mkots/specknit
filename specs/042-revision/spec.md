# Feature Specification: Changed requirements need a revision

**Feature Branch**: `042-revision`

**Created**: 2026-12-26

**Status**: Implemented

**Input**: User description: "Let the gate fail when a requirement changed without a new revision" (issue 101)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - No silent change of a promise (Priority: P1)

Somebody changes "at least 8 characters" to "at least 12 characters" and leaves the revision as it is. The code and the test still count
for the requirement, although nobody looked at them. The gate has to stop that.

**Why this priority**: Everything that specknit says about code and tests depends on the revision.

**Independent Test**: Change the text of a requirement with code and run the gate against the commit before.

**Acceptance Scenarios**:

1. **Given** a changed text at the same revision, **When** the gate runs with the rule and a base, **Then** it fails and shows the old
   and the new text.
2. **Given** the same change with a new revision, **When** the code and the test follow, **Then** the gate passes.

---

### User Story 2 - Repair a typo without noise (Priority: P1)

A person corrects a typo. They confirm that the meaning is the same, and nothing else has to change.

**Why this priority**: If every correction raised a revision, nobody would take a new revision seriously.

**Independent Test**: Confirm a changed text, run the gate, and change the text again.

**Acceptance Scenarios**:

1. **Given** a confirmed change, **When** the gate runs, **Then** it passes.
2. **Given** a confirmed change, **When** the text changes again, **Then** the gate fails until somebody decides about that, too.

### Edge Cases

- The gate has the rule and no base, or a base that does not exist.
- The requirement moved to another file, or only its line breaks changed.
- Nothing was linked to the requirement when its text changed, and the same branch adds its first code, or adds none.
- Two confirmed changes are between the base and now.
- An ID is defined twice.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: What counts as a change

`req:revision/fr-001#2`

A requirement MUST count as changed without a revision if its title or its text differ from the merge base as `specknit review` compares
them, its revision is the same, code or tests are linked to it in the base or now, and nobody confirmed the change. Design items do not count, and neither does
a requirement that the base does not have.

Needs: impl, test, req:review/fr-004#*

#### FR-002: Check

`req:revision/fr-002#1`

`specknit revision check` MUST list these requirements with their place, the lines that are gone and the lines that are new, and the
confirmed ones apart. The exit code is `1` if there is one that is not confirmed, and `2` if the base cannot be compared.

Needs: impl, test, req:review/fr-001#*

#### FR-003: Rule of the gate

`req:revision/fr-003#1`

With the rule `require_revision_on_change`, each of these requirements MUST be a finding of `specknit gate`, with the old and the new
lines. The gate compares with `--revision-base`, or else with `--base`. The former does not limit what is evaluated. Without a
base, the report says that texts were not compared, and with the profile `ci` a demanded rule is an error. So is a base that cannot be
compared.

Needs: impl, test, req:policy/fr-002#*, req:affected/fr-001#*

#### FR-004: Raise a revision

`req:revision/fr-004#1`

`specknit revision bump` MUST raise the last number of the revision in the ID of a requirement, in the document that defines it, and
change nothing else. It MUST list what still has the old one: code, tests, references of other items, and lines of documents. An
ID that does not exist or is defined twice is refused.

Needs: impl, test

#### FR-005: Confirm an editorial change

`req:revision/fr-005#1`

`specknit revision confirm` MUST show both texts, ask on the terminal, and record the answer only if it is yes. Without a terminal, as
for an agent, it records nothing and exits with `2`. `--preview` shows the texts without asking.

Needs: impl, test

#### FR-006: What a confirmation is worth

`req:revision/fr-006#1`

A confirmation MUST count only for the change from exactly the old to exactly the new text at that revision, and for changes that a chain of
them covers. It is recorded in `editorial.json` next to the document. A file that cannot be read is an error.

Needs: impl, test

### Key Entities

- **Confirmation**: a person's statement that two texts of a requirement mean the same.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- specknit's own CI compares each pull request with `main`.

## Assumptions

- `specknit review` stays advice and does not change.
- Changed needs at the same revision do not count: a new reference is no other promise.
- While nothing is linked to a requirement in the base and now, its text can change freely, so drafts make no noise. A branch that also implements the
  new text changes what the reviewers of the old one agreed on.
