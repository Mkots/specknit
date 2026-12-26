# Feature Specification: Check only what a change affects

**Feature Branch**: `033-affected`

**Created**: 2026-12-24

**Status**: Implemented

**Input**: User description: "Add a unified verification gate with dependency-aware reviews and incremental checks for monorepos" (issue 68, part 3)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A fast gate for a pull request (Priority: P1)

A team has a workspace with many packages. A pull request changes one of them. CI should run the tests of the affected
requirements and check these requirements in full, without the reports of the other packages.

**Why this priority**: Without it, a large workspace runs everything for each change, or nothing useful.

**Independent Test**: Change a helper that two of three packages use, and run `specknit gate --base main`.

**Acceptance Scenarios**:

1. **Given** a helper that two packages use, **When** it changes, **Then** the requirements of both are evaluated, both reviews are
   stale, and the third package needs no report.
2. **Given** the plan of `specknit tests --base main`, **When** its commands have run, **Then** the gate has every report that it
   needs.
3. **Given** a corrected sentence in a README, **When** the gate runs, **Then** it passes and its first word says that nothing is
   affected.

---

### User Story 2 - No defect hides behind the selection (Priority: P1)

The maintainer merges on the result of the affected part and wants to know that the full run would have found the same.

**Independent Test**: Introduce single defects into a clean project, and compare both modes.

**Acceptance Scenarios**:

1. **Given** a removed tag or a deleted requirement, **When** the gate runs with a base, **Then** the broken links are named.
2. **Given** a changed lock file or a base that is not there, **When** the gate runs, **Then** it evaluates everything and says why.

### Edge Cases

- A file was renamed or deleted, and only the base has it.
- A requirement of another feature relies on the changed one, at any revision or at a fixed one.
- An import cannot be resolved.
- A changed file belongs to no package, or the project has none.
- Changes are not committed yet.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Scope

`req:affected/fr-001#1`

`specknit gate --base REVISION` MUST compare the working tree with the merge base, uncommitted and untracked files included, and
evaluate the requirements that the change can affect. The report names the requested and the effective scope, the commits, whether
there are uncommitted changes, and how many requirements were not evaluated. A pass of a part is never called one of the project.

Needs: impl, test, req:review/fr-001#*

#### FR-002: Where the selection starts

`req:affected/fr-002#2`

A requirement MUST be selected if one of these differs between the base and now: its definition, its links, a file of the package
that holds its code or tests and that is no document (`req:impact-inputs/fr-001`), a file that its code or tests rely on, the contract
of one of its scenarios, or the scenarios, edge cases or reviews of its feature. Files that only the base has count like changed ones.

Needs: impl, test, req:review-inputs/fr-001#*, req:impact-inputs/fr-001#*

#### FR-003: What relies on it

`req:affected/fr-003#1`

The selection MUST include the requirements that rely on a selected one, also in other features and through a reference to a fixed
revision, and those with code or tests in a package that depends on a changed one. Each selected requirement has at least one reason
with the way to it.

Needs: impl, test, req:impact/fr-002#*

#### FR-004: Every obligation

`req:affected/fr-004#1`

A selected requirement MUST be evaluated like in a full run, with all its tests, projects, scenarios, edge cases and reviews. The
links of the whole project are always checked.

Needs: impl, test, req:gate/fr-003#*

#### FR-005: In doubt more

`req:affected/fr-005#2`

A requirement whose code or tests have an import that cannot be resolved MUST be selected with every change that is not only one of
documents. The gate MUST evaluate the whole project if a file outside of all packages changed that is no document, if a declared global
input changed, if the project has no packages and a file changed that is no document, or if the base cannot be compared. The reasons are
part of the report.

Needs: impl, test, req:impact-inputs/fr-002#*, req:impact-inputs/fr-003#*

#### FR-006: Nothing affected

`req:affected/fr-006#3`

If the change affects no requirement and the links are sound, the gate MUST pass and exit with `0`, and every form of the report MUST
tell this from a pass with evaluated requirements: the first line begins with `NO IMPACT` instead of `PASS`, and the HTML file and the
run summary say "no impact" instead of "clean". A change that removes requirements and affects no other one is not without impact: it begins with
`ONLY REMOVED`. The JSON and the step outputs have the field `evaluation` with `evaluated`, `no_impact`, `only_removed`, `no_requirements` for a project without any, or `not_started`. The verdict keeps its three values. No impact differs from every reason
to evaluate more.

Needs: impl, test, req:gate/fr-009#*

#### FR-007: One selection for plan and gate

`req:affected/fr-007#1`

`specknit tests` MUST select every package with a test of a requirement that the gate would evaluate, and recommend the full suite
if the gate would evaluate everything, with the same reasons.

Needs: impl, test, req:test-plan/fr-002#*

#### FR-008: Reports of other packages

`req:affected/fr-008#1`

Reports about other packages MUST NOT be needed, and what they say does not count. The gate gives the number of requirements it
evaluated, and of the reports and source files it read.

Needs: impl, test

#### FR-009: Both sides

`req:affected/fr-009#1`

Imports MUST be followed from the code and the tests of all requirements, in the working tree and in the base, so that a file that was
deleted, renamed or replaced still leads to what relied on it. Each file is read at most once on each side.

Needs: impl, test

#### FR-010: No empty evaluation for chosen files

`req:affected/fr-010#1`

If a file that `gate.require_evaluation` names changed since the base and no requirement was evaluated, the gate MUST fail with the finding
`scope.nothing_evaluated`, which names each such file and its pattern. The setting is a list of patterns, shared or in a profile, and
is empty by default. Other changes and an evaluation of at least one requirement are not concerned.

Needs: impl, test, req:config/fr-003#*

### Key Entities

- **Selection**: the requirements to evaluate, each with its reasons.
- **Fallback**: a reason to evaluate everything.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- `mise run benchmark` compares a full run, a change in one package and one in a shared helper, and the localized change reads
  only the reports of its package.

## Assumptions

- Packages are those of a pnpm workspace. A Rust project is one unit, because its tests start programs that the source does not
  name.
- The packages in the manifests are trusted: a test that needs another package without an import or a dependency is not found.
- A full run stays necessary on a schedule and before a release.
