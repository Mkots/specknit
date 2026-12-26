# Feature Specification: What a change of a file means

**Feature Branch**: `044-impact-inputs`

**Created**: 2026-12-26

**Status**: Implemented

**Input**: User description: "Stop treating Markdown that the application uses as documentation" (issue 104)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Content that the application reads (Priority: P1)

A website reads its pages from a directory of Markdown files when it is built. Someone changes a page. The tests of the website have to
run, and its requirements have to be evaluated, although no import leads to the page.

**Why this priority**: Without it, the gate passes with nothing evaluated, which is the wrong answer in the dangerous direction.

**Independent Test**: Change a Markdown file that a package reads by listing a directory, and run `specknit gate --base main`.

**Acceptance Scenarios**:

1. **Given** Markdown in a package that is loaded at run time, **When** it changes, **Then** the package and those that depend on it
   are selected by the gate and by the plan of the tests.
2. **Given** the README of the project or of a package, **When** a sentence is corrected, **Then** nothing is affected.

---

### User Story 2 - Say what the name does not (Priority: P2)

A team keeps prompts, generated documentation and a shared configuration in places that specknit cannot understand, and wants to say
once what a change of them means.

**Why this priority**: The default covers the common case. This is for all others.

**Independent Test**: Declare a data file as documentation, as a runtime input and as a global input, and compare what a change of it
selects.

**Acceptance Scenarios**:

1. **Given** a file in two lists, **When** it changes, **Then** the list that selects more counts.
2. **Given** a selection because of a declaration, **When** the gate or the plan gives its reasons, **Then** they name the
   setting and its pattern.

### Edge Cases

- Only the base has the file or its package.
- A runtime input is outside of all packages, so nothing says who reads it.
- A change adds itself to the documentation.
- A document is imported by a test, so it matters whatever its kind.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Markdown in a package

`req:impact-inputs/fr-001#1`

Markdown in a package of the workspace, on either side of the comparison, MUST count as a part of the package. These are documents: a file
named README, CHANGELOG, CONTRIBUTING, CODE_OF_CONDUCT, SECURITY, LICENSE, AGENTS or CLAUDE, whatever its case, Markdown outside of all
packages, and everything in `specs/`, `.specify/` and `.claude/`. `gate`, `tests`, `impact` and `context` give the same answer.

Needs: impl, test

#### FR-002: Declarations

`req:impact-inputs/fr-002#1`

A project MUST be able to declare files as documentation, as runtime inputs of their package or as global inputs. A declaration wins
over the name and the place of a file. If several have a file, a global input wins over a runtime input, and that over
documentation. A change of `specknit.toml` always counts, whatever is declared.

Needs: impl, test, req:config/fr-008#*

#### FR-003: Global inputs

`req:impact-inputs/fr-003#1`

A change of a global input MUST lead to an evaluation of the whole project, also if the file is in a package. The plan of the tests
then recommends the full suite.

Needs: impl, test

#### FR-004: The declaration as a reason

`req:impact-inputs/fr-004#1`

If a declaration makes a file count, the reason for the selected requirement, the selected package or the full evaluation MUST name the
setting and its pattern, as text and as JSON.

Needs: impl, test

### Key Entities

- **Document**: a file whose change no test can notice, unless a test imports it.
- **Runtime input**: a file that a package reads when it runs. It counts like source code of the package.
- **Global input**: a file that can matter to every package.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- specknit's own skills, templates and website content are declared as runtime inputs, and `docs/` as documentation.

## Assumptions

- `untraced` keeps its rule: Markdown never needs a tag, because it has no place for one, whatever it is used for.
- `[[scenarios.inputs]]` stays. It says which file relies on which, for one test. These lists say what a file is, for everything.
- A runtime input outside of all packages leads to an evaluation of everything.
- Finding out at run time what an application reads is out of scope.
