# Feature Specification: Missing edge cases

**Feature Branch**: `023-edges`

**Created**: 2026-12-24

**Status**: Implemented

**Input**: User description: "Find missing edge cases during specification and carry accepted outcomes into scenarios"
(issue 57)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Find what the requirements leave open (Priority: P1)

A spec allows withdrawals of at least $10. Its author asks for edge cases and gets concrete ones, each with the result that
the documents define, or with a question where they define none.

**Why this priority**: A requirement can have passing tests while important behaviour is undecided.

**Independent Test**: Describe the withdrawals, run `/specknit-edges --feature withdrawals`, and read the proposals.

**Acceptance Scenarios**:

1. **Given** a scenario for $10, **When** the author runs the skill, **Then** it proposes that $9.99 is rejected and
   $10.01 accepted, and does not propose $10 again.
2. **Given** no rule about precision, **When** the author runs the skill, **Then** it asks what happens with $10.001
   instead of assuming an answer.
3. **Given** a list of proposals, **When** the author has not answered, **Then** no file has changed.

---

### User Story 2 - Keep the decisions (Priority: P1)

The author decides one question, leaves another open and dismisses a third. The next analysis builds on that.

**Why this priority**: An analysis that forgets its answers is asked the same questions each time.

**Independent Test**: Record the decisions and run `specknit edges` twice, with a change of the requirement in between.

**Acceptance Scenarios**:

1. **Given** the decision to reject fractional cents and a scenario for it, **When** the author runs `specknit edges`,
   **Then** the $10 case and the fractional cents are listed once each, and the duplicate submission is still open.
2. **Given** a dismissed case, **When** the text of its requirement changes, **Then** the case is named as one that needs
   another look.
3. **Given** a dismissal without a reason or a name, **When** the author runs `specknit edges`, **Then** the case counts as
   unresolved.

---

### User Story 3 - Carry accepted cases into the work (Priority: P2)

A case that is accepted and has no test becomes one task, however often the analysis runs.

**Why this priority**: A decision without a test is lost again.

**Independent Test**: Accept a case, write a task for it, and look at the case in `specknit edges`.

**Acceptance Scenarios**:

1. **Given** a missing case and a task that quotes its name, **When** the author runs `specknit edges`, **Then** the case
   names the task.

### Edge Cases

- The feature has neither `edges.md` nor `scenarios.md`. The command lists the requirements that have no case yet, and is
  no error.
- One case is written down twice. It is listed once, and the second line is named.
- The document says that a case is open or dismissed, and a scenario says that it applies. The contradiction is named.
- A lone revision does not show a changed text, because the text of a requirement without code changes at the same revision.
- `scenarios.md` still has undecided lines of the template that name no requirement. They are no cases.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Skill

`req:edges/fr-001#1`

`specknit init` MUST install a skill `specknit-edges` that looks for missing edge cases of a feature or of one requirement.
It reads the contracts, the clarifications and the scenarios first, and considers limits and the values next to them, empty
and invalid input, encoding, precision, order, retries, concurrency, authorization and recovery only where they matter for the
requirement. Each candidate has a concrete input or sequence of events, a requirement, and the expected result with its
source, or a question if the documents allow several results. It invents no rule.

Needs: impl, test

#### FR-002: Proposals before changes

`req:edges/fr-002#1`

The skill MUST show its proposals and wait for the answer before it changes a file. It keeps what people wrote, existing
scenarios and their reviews. It creates no tests and no tags, and only a person dismisses a case.

Needs: test

Without `impl`: this is a rule for the text of the skill.

#### FR-003: Document for decisions

`req:edges/fr-003#1`

`specknit edges setup` MUST create `edges.md` in a feature that has a spec, and keep an existing one. Its table has a line
for each case with the requirement, the decision, the expected result or the question, the source, the reason, who decided,
and the text of the requirement that it was checked against. The document starts without cases, and adds no items and no
syntax for flashtrace. A missing column, or a line with another number of cells, is an error that names the place.

Needs: impl, test

#### FR-004: One state for each case

`req:edges/fr-004#1`

`specknit edges` MUST list the cases of `edges.md` and of `scenarios.md`, with one entry for a name and a requirement that both
have, and one of these states:

- **covered**: a scenario that applies names it, and each test of that scenario is linked to the current revision of the
  requirement
- **missing**: the result is defined, but the scenario or a linked test is absent
- **unresolved**: nobody has decided it, or the entry lacks what its decision needs
- **dismissed**: a person decided against it, with a reason and a name
- **not applicable**: it cannot happen here

An accepted case needs a source that exists. A second line for the same case, and a decision that contradicts the scenario,
are named.

Needs: impl, test

#### FR-005: Results stay apart

`req:edges/fr-005#1`

The results of the tests MUST be shown next to the state and not change it. The scenarios, the trace and `verify` keep their
verdicts. The exit code is `0` if every case is covered, dismissed or not applicable and none needs another look, and `1`
otherwise.

Needs: impl, test

#### FR-006: Another look

`req:edges/fr-006#1`

`specknit edges` MUST give a short fingerprint of the revision and the text of each requirement, in which whitespace and
the needs do not count. A case in `edges.md` whose recorded fingerprint is missing or differs needs another look, whatever
its state is.

Needs: impl, test, test:edges/fr-006-needs

#### FR-007: One requirement

`req:edges/fr-007#1`

`--requirement` MUST limit the output and the exit code to one requirement, which is found like in `specknit query` and also
selects the feature. An unknown requirement is an error.

Needs: impl, test

#### FR-008: Tasks

`req:edges/fr-008#1`

`specknit edges` MUST name the tasks of the feature that quote the name of a case, open and done ones.

Needs: impl, test

#### FR-009: Other skills

`req:edges/fr-009#1`

The skills MUST carry the cases on: specify offers the analysis, clarify asks about unresolved cases and records the
answer in the spec and in `edges.md`, plan and tasks take up the missing ones with one task for each, analyze and
converge name those without a task.

Needs: test

Without `impl`: this is a rule for the texts of the skills.

### Key Entities

- **Case**: a concrete input or sequence of events for one requirement, known by its name.
- **Decision**: accepted, open, dismissed or not applicable.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- For the withdrawals of issue 57, the output of a second analysis has each case once, and only the duplicate submission is
  open.

## Assumptions

- Whether a scenario checks the right thing is left to the review in `scenarios.md`.
- Contracts can define a result, but a change in one does not ask for another look. Only the requirement does.
- A renamed case is a new case.
