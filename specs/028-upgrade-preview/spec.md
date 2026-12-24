# Feature Specification: Preview of an upgrade

**Feature Branch**: `028-upgrade-preview`

**Created**: 2026-12-24

**Status**: Implemented

**Input**: User description: "Preview what an upgrade of skills and templates changes" (issue 48)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Look before the upgrade (Priority: P1)

A new version of specknit is installed. The developer wants to know what `specknit init` is going to do with the files,
some of which they changed.

**Why this priority**: Nobody likes to find out afterwards.

**Independent Test**: Preview in a project with an old and an edited skill, and compare the directory before and after.

**Acceptance Scenarios**:

1. **Given** an untouched old skill and an edited one, **When** the upgrade is previewed, **Then** the first is listed as
   updated and the second as kept, and no file changed.

---

### User Story 2 - Take over a change by hand (Priority: P2)

An edited skill is not updated. The developer wants to see what the bundled one has, to copy the useful parts.

**Why this priority**: Without it, an edited skill never gets better.

**Independent Test**: Ask for the differences in the same project.

**Acceptance Scenarios**:

1. **Given** an edited skill, **When** the differences are shown, **Then** they include this skill.

### Edge Cases

- The directory does not exist yet. The preview does not create it.
- The upgrade would be refused, for example because of a link out of the project. The preview is refused, too.
- Files differ only in their line endings.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Preview

`req:upgrade-preview/fr-001#1`

`specknit init --dry-run` MUST list the files that would be created, updated, left unchanged, or kept because they were
edited, the manifest included. The same command without the option MUST then do exactly that.

Needs: impl, test, req:core/fr-012#*, req:core/fr-013#*

#### FR-002: Differences

`req:upgrade-preview/fr-002#1`

`specknit init --diff` MUST show the same list and the differences between the installed and the bundled text of each file
that would be updated, and of each one that is kept. It is a preview as well.

Needs: impl, test

#### FR-003: No change

`req:upgrade-preview/fr-003#1`

A preview MUST NOT create, change or remove anything, whatever the other options are. If the real run would be refused, the
preview MUST be refused with the same message.

Needs: impl, test

#### FR-004: Files that are not bundled

`req:upgrade-preview/fr-004#1`

Neither a preview nor an upgrade may name or change skills and templates that specknit does not bundle. An existing
constitution is never listed as updated.

Needs: impl, test, req:core/fr-014#*

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- The preview of this repository after a change in `assets/` shows that change and nothing else.

## Assumptions

- The content of new files is not shown, because there is nothing to compare it with.
