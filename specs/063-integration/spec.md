# Feature Specification: Integration with an attested verdict

**Feature Branch**: `063-integration`

**Created**: 2026-12-28

**Status**: Draft

**Input**: User description: "Integrate claimed work atomically with an attested verdict" (issue 206, step D of issue 202)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Decide who may attest work, and how sure it has to be (Priority: P1)

A team lets agents work on its tasks. It names those whose verdict about a change counts, apart from the people who make changes, and the level of enforcement that it wants at least.

**Why this priority**: Everything else in the integration, and the signed reviews of issue 207, relies on these settings.

**Independent Test**: Write the settings, and compare them with those of an earlier revision.

**Acceptance Scenarios**:

1. **Given** a member, **When** their key or name is also that of a verifier, **Then** the settings are refused.
2. **Given** a level above `advisory` and no verifier, **When** any command reads the settings, **Then** they are refused.
3. **Given** a change that adds a verifier or lowers the level, **When** `specknit policy diff` compares it with its base, **Then** both are shown as weaker.

### Edge Cases

- One person has the key of a member and of a verifier.
- A verifier is removed, and nobody is left who could attest anything.
- The level stays the same, but rights on a forge take the place of a hook.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: The verifiers

`req:integration/fr-001#1`

`[coordination]` MUST have `verifiers`, a list of public SSH keys for each name, apart from `members`. The rules for names and keys are those of the members. A name or key that is in both lists is refused with exit code `2`, because whoever does the work must not be who attests it.

Needs: impl, test, req:claims/fr-009#1

#### FR-002: The lowest level

`req:integration/fr-002#1`

`coordination.minimum_enforcement` MUST be `advisory`, `checked` or `enforced`, and is `advisory` by default. The other two are refused without a verifier, exit code `2`. `coordination.enforced_by` MUST be `hook` or `forge`, and is `hook` by default. It says what keeps the main branch
from moving without a verdict. `forge` is a statement of the administrator, because nobody can see the rights on a forge from outside.

Needs: impl, test, req:integration/fr-001#1

#### FR-003: Weaker settings are shown

`req:integration/fr-003#1`

`specknit policy diff` MUST show as weaker a lower level, `forge` in place of `hook`, and each new key of a verifier, also that of a new one. The opposite of each is shown as stronger.

Needs: impl, test, impl:integration/fr-003-verifiers, req:policy-diff/fr-001#*

### Key Entities

- **Verifier**: a person or a machine whose signed verdict about a change counts as attested. It has a key that no agent can read.
- **Level of enforcement**: how sure it is that the main branch only gets work that was claimed and checked.

## Assumptions

- The settings are the first step. The commands that use them follow in this feature, and until then nothing enforces the level.
- Issue 207 needs people and their keys as well. It uses these lists and makes no third one.
