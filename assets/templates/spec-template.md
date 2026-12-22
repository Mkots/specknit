# Feature Specification: [FEATURE NAME]

**Feature Branch**: `[###-feature-name]`

**Created**: [DATE]

**Status**: Draft

**Input**: User description: "$ARGUMENTS"

## User Scenarios & Testing *(mandatory)*

<!--
  IMPORTANT: User stories should be PRIORITIZED as user journeys ordered by importance.
  Each user story/journey must be INDEPENDENTLY TESTABLE - meaning if you implement just ONE of them,
  you should still have a viable MVP (Minimum Viable Product) that delivers value.

  Assign priorities (P1, P2, P3, etc.) to each story, where P1 is the most critical.
  Think of each story as a standalone slice of functionality that can be:
  - Developed independently
  - Tested independently
  - Deployed independently
  - Demonstrated to users independently
-->

### User Story 1 - [Brief Title] (Priority: P1)

[Describe this user journey in plain language]

**Why this priority**: [Explain the value and why it has this priority level]

**Independent Test**: [Describe how this can be tested independently - e.g., "Can be fully tested by [specific action] and delivers [specific value]"]

**Acceptance Scenarios**:

1. **Given** [initial state], **When** [action], **Then** [expected outcome]
2. **Given** [initial state], **When** [action], **Then** [expected outcome]

---

### User Story 2 - [Brief Title] (Priority: P2)

[Describe this user journey in plain language]

**Why this priority**: [Explain the value and why it has this priority level]

**Independent Test**: [Describe how this can be tested independently]

**Acceptance Scenarios**:

1. **Given** [initial state], **When** [action], **Then** [expected outcome]

---

### User Story 3 - [Brief Title] (Priority: P3)

[Describe this user journey in plain language]

**Why this priority**: [Explain the value and why it has this priority level]

**Independent Test**: [Describe how this can be tested independently]

**Acceptance Scenarios**:

1. **Given** [initial state], **When** [action], **Then** [expected outcome]

---

[Add more user stories as needed, each with an assigned priority]

### Edge Cases

<!--
  ACTION REQUIRED: The content in this section represents placeholders.
  Fill them out with the right edge cases.
-->

- What happens when [boundary condition]?
- How does system handle [error scenario]?

## Requirements *(mandatory)*

<!--
  ACTION REQUIRED: Replace the sample requirements below with real ones.

  Every requirement is a flashtrace item and needs all of these parts:
  - a heading with the requirement number and a short title
  - its ID on a line of its own, in backticks: type req, this feature's group,
    the lower-case requirement number, and a revision that starts at 1
  - one MUST statement
  - a "Needs:" line at column 0. An indented one is ignored without a warning.

  Raise the revision only when the meaning of a requirement changes. flashtrace
  then reports the code and tests written for the old revision.

  Mark anything unclear in the statement itself with a NEEDS CLARIFICATION note
  in square brackets, followed by a colon and the question.

  Do not put sample IDs in comments or code fences: flashtrace reads those too.
-->

### Functional Requirements

#### FR-001: [Short title]

`req:[GROUP]/fr-001#1`

System MUST [specific capability, e.g., "allow users to create accounts"]

Needs: impl, test

#### FR-002: [Short title]

`req:[GROUP]/fr-002#1`

Users MUST be able to [key interaction, e.g., "reset their password"]

Needs: impl, test

### Key Entities *(include if feature involves data)*

- **[Entity 1]**: [What it represents, key attributes without implementation]
- **[Entity 2]**: [What it represents, relationships to other entities]

## Success Criteria *(mandatory)*

<!--
  ACTION REQUIRED: Define measurable success criteria.
  These must be technology-agnostic and measurable.

  A criterion that an automated test can check is written like a functional
  requirement: heading, ID line (sc- instead of fr-) and "Needs: test".
  Any other criterion stays prose, as a plain bullet without a number.
-->

### Measurable Outcomes

#### SC-001: [Short title]

`req:[GROUP]/sc-001#1`

[Testable metric, e.g., "Search results appear within 1 second for 10,000 records"]

Needs: test

### Outcomes Checked by Hand

- [Outcome no automated test can check, e.g., "90% of users complete the primary task on first attempt"]

## Assumptions

<!--
  ACTION REQUIRED: The content in this section represents placeholders.
  Fill them out with the right assumptions based on reasonable defaults
  chosen when the feature description did not specify certain details.
-->

- [Assumption about target users, e.g., "Users have stable internet connectivity"]
- [Assumption about scope boundaries, e.g., "Mobile support is out of scope for v1"]
- [Assumption about data/environment, e.g., "Existing authentication system will be reused"]
- [Dependency on existing system/service, e.g., "Requires access to the existing user profile API"]
