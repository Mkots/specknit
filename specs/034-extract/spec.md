# Feature Specification: Requirements of an existing application

**Feature Branch**: `034-extract`

**Created**: 2026-12-24

**Status**: Implemented

**Input**: User description: "Extract behavioral requirements from a monorepo" (issue 80)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Describe what an application does (Priority: P1)

A product owner has an application without specifications. The skill reads it and writes requirements in the usual
format, grouped by what users can do, and notes where each of them comes from.

**Why this priority**: Everything else builds on these requirements.

**Independent Test**: Run `/specknit-extract` on a small monorepo and read the specifications and the ledger.

**Acceptance Scenarios**:

1. **Given** a form in one package and its validation in another, **When** the skill reads both, **Then** one feature describes the registration, without naming a framework.
2. **Given** a rule that no test and no document states, **When** the skill infers it from the code, **Then** the ledger calls it inferred, and nobody has approved it.

---

### User Story 2 - Review what was found (Priority: P1)

The owner goes through the candidates, approves some and rejects others.

**Why this priority**: An inference that nobody confirmed must not become a requirement of the next product.

**Independent Test**: Fill in the ledger by hand and run `specknit extract` after each step.

**Acceptance Scenarios**:

1. **Given** a requirement without a line in the ledger, **When** the owner runs `specknit extract`, **Then** it is named, and the exit code is 1.
2. **Given** an approved requirement whose text changed since, **When** the owner runs `specknit extract`, **Then** it needs another look.
3. **Given** a route that nobody examined, **When** the owner runs `specknit extract`, **Then** it is counted as unexamined, however complete the requirements look.

### Edge Cases

- A requirement was rejected and a later run finds it again.
- The evidence contradicts itself, or the behaviour looks like a bug.
- A line of the ledger names a requirement that is gone.
- The ledger or the inventory does not exist, or its table is broken.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: The skill

`req:extract/fr-001#1`

`specknit init` MUST install a skill that takes a repository, a path or a feature as its scope and writes requirements
into the current project, the analysis workspace. It accepts documentation, existing tests and supplied observations of a
running application as evidence. It MUST NOT change the application, install its dependencies or run its scripts.

Needs: impl, test

#### FR-002: What is captured

`req:extract/fr-002#1`

The skill MUST group requirements by what users can do, across packages, and cover business rules, variants of the
configuration, validation, permissions, visible states, errors, edge cases, observable API contracts and dependencies between
features. Frameworks and internal algorithms stay out. A repeated run keeps IDs and the decisions of people.

Needs: impl, test

#### FR-003: Ledger and inventory

`req:extract/fr-003#1`

`specknit extract setup` MUST create `evidence.md` and `inventory.md` in `.specify/extraction/`, and leave files that exist
alone.

Needs: impl, test

#### FR-004: State of each requirement

`req:extract/fr-004#1`

`specknit extract` MUST show for each requirement in `specs/` whether it is approved, open, rejected, changed since the
decision, or not recorded. Its basis is observed, documented, inferred or unknown. An approval counts only with evidence, the
name of a person, and the fingerprint of the current text. An inferred or unknown basis, and a flag such as a conflict, a
possible bug or an assumption, also need a reason.

Needs: impl, test

#### FR-005: Coverage of the inventory

`req:extract/fr-005#1`

`specknit extract` MUST show for each route, flow and variant in the inventory whether it is covered by requirements that
exist, excluded with a reason, unresolved or unexamined, and say that this does not prove that the inventory is complete.

Needs: impl, test

#### FR-006: Verdict

`req:extract/fr-006#1`

`specknit extract` MUST exit with `1` while a requirement is not approved, an entry is unresolved or unexamined, or a line is
contradictory, and with `2` if a document is missing or cannot be read. `--json` has the same content.

Needs: impl, test

### Key Entities

- **Analysis workspace**: the project with the evidence. It is private and never handed over.
- **Ledger**: one line for each candidate, with its evidence and the decision.
- **Inventory**: the entry points that were found, and what became of them.

## Assumptions

- Whoever fills in "Decided by" is trusted, as in `edges.md`.
- The judgement of the skill is checked by hand with `tests/fixtures/rewrite/`.
