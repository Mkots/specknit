# Feature Specification: Reviews that know what a test relies on

**Feature Branch**: `032-review-inputs`

**Created**: 2026-12-24

**Status**: Implemented

**Input**: User description: "Add a unified verification gate with dependency-aware reviews and incremental checks for monorepos" (issue 68, part 2)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Notice an assertion that got lost in a helper (Priority: P1)

A checkout test calls `expectDeclined(response)`. Somebody removes the assertion on the reason from this shared helper. The test
is the same to the byte and passes. The reviewer has to learn that it no longer checks what they confirmed.

**Why this priority**: Until now such a review stayed current.

**Independent Test**: Record a review, weaken the helper, and look at the state of the review.

**Acceptance Scenarios**:

1. **Given** a current review of a test that reaches a helper through a fixture, **When** the helper loses an assertion, **Then**
   the review is stale, and the way from the test to the helper is named.
2. **Given** another test in the same file that uses other helpers, **When** the first helper changes, **Then** its review stays
   current.
3. **Given** a helper that got a comment and other line breaks, **When** the state is shown, **Then** the review is current.

---

### User Story 2 - Know where the view ends (Priority: P1)

A test loads a module whose name is computed. The reviewer wants to be told, and to say what it loads.

**Independent Test**: Use a computed import, and declare its files in `specknit.toml`.

**Acceptance Scenarios**:

1. **Given** a computed import, **When** the state is shown, **Then** the review is unverifiable, and the message says how to
   declare the files.
2. **Given** a declaration with a pattern, **When** a file that fits is added, changed or removed, **Then** the review is stale.

### Edge Cases

- Modules import each other in a circle, or two of them share a helper.
- An alias or a re-export leads to another file than before.
- A manifest names a path that leaves the project, and maybe comes back into it.
- A helper is deleted.
- A review was recorded before this feature.
- The test imports the code that it tests.
- A Rust helper gets its name from a macro, or the test takes it from a module with a glob.
- A method is implemented in another file than its type.
- A hook in an enclosing suite changes, or one in another suite.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: What a test relies on

`req:review-inputs/fr-001#1`

The inputs of a test MUST be what can change its assertions or its data: the helpers, constants and hooks around it, fixtures,
mocks, imported assertions, setup files, configuration, test data and declared files, directly or through others, also in other
packages. The content of the contract that a scenario names is an input of its review. Circles end, and shared inputs count once.

Needs: impl, test

#### FR-002: Code under test

`req:review-inputs/fr-002#1`

A file with a tag for an implementation is the code under test. Its place MUST be an input, and neither its content nor what it
relies on is. Packages from a registry count by their name. A declaration for the file overrides this.

Needs: impl, test

#### FR-003: JavaScript and TypeScript

`req:review-inputs/fr-003#1`

For tests of Vitest and Playwright the inputs MUST be single declarations where they can be told apart, and whole files otherwise.
Statements of the file and of the suites and conditions around the test are inputs. Another test in the same file is none.

Needs: impl, test

#### FR-004: Rust

`req:review-inputs/fr-004#2`

For Rust tests the inputs MUST be the items that the test names, directly or through others, in its file and in other modules,
including those of other crates of the project, as well as files that `include_str!` and the like name. What is used without being
named belongs to them: implementations of a type or a trait, traits whose functions are called, and macros.

If a macro or an attribute in another module can declare something that the source does not show, or if a name cannot be found there,
the whole file of the module MUST be the input.

A review that was recorded with the whole file of a module MUST stay current as long as the file is the same.

Needs: impl, test, impl:review-inputs/fr-004-items, impl:review-inputs/fr-004-crates

#### FR-005: Declared inputs

`req:review-inputs/fr-005#1`

`[[scenarios.inputs]]` in `specknit.toml` MUST add the files that fit the patterns `paths` to whatever relies on a file that fits
`of`. What cannot be resolved in a file under `of` counts as declared. A pattern of `paths` that fits no file is a reason for
doubt.

Needs: impl, test

#### FR-006: Doubt

`req:review-inputs/fr-006#1`

If an import cannot be resolved, or a file on the way cannot be understood, a review MUST be unverifiable unless a known change
makes it stale. The message names the place and says what to do. Such a scenario cannot be approved.

Needs: impl, test, req:scenario-review/fr-005#*

#### FR-007: The record

`req:review-inputs/fr-007#1`

`reviews.json` MUST hold the inputs with their places and fingerprints. White space and comments do not count in JavaScript,
TypeScript and Rust, and white space between the values does not count in JSON. In other files every byte counts. A review that was
recorded without inputs is unverifiable until a person renews it, and nothing else fills them in.

Needs: impl, test, req:scenario-review/fr-009#*

#### FR-008: Explained changes

`req:review-inputs/fr-008#1`

The preview of a review MUST list its inputs. A stale review MUST name each input that was added, removed, changed or found in
another file, with the way from the test.

Needs: impl, test

#### FR-009: Where an import leads

`req:review-inputs/fr-009#2`

For JavaScript and TypeScript, relative imports, re-exports, aliases of `tsconfig.json`, `package.json` and Vite, and packages of the
workspace MUST be followed to the source, also if the manifest names what a build writes. The tag of an implementation ends the way
(`req:review-inputs/fr-002`).

Nothing outside of the project MUST be looked for or read because of a path in the source, a `package.json`, a `tsconfig.json` or a
`Cargo.toml`. An import that such a path would lead out of the project is a reason for doubt, and for JavaScript and TypeScript the
message names the manifest.

Needs: impl, test

#### FR-010: What a runner loads

`req:review-inputs/fr-010#1`

The configuration of Vitest or Playwright for a test MUST be an input, whichever runner the test imports, and so MUST the setup
and teardown files that it names.

Needs: impl, test

#### FR-011: Loaded without an import statement

`req:review-inputs/fr-011#1`

In JavaScript and TypeScript, `import()` and `require()` with a constant, `import.meta.glob`, files in `__mocks__` for a mocked module,
snapshots, and a file that a string with `/` names MUST be inputs. A string names only a file that exists and that Git does not ignore,
because others are what a run leaves behind. A computed `import()` or `require()` is a reason for
doubt.

Needs: impl, test

### Key Entities

- **Input**: a declaration, a file or the name of a package that a test relies on.
- **Way**: the files from the test to an input.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- For a stale review the reader opens the right helper first.

## Assumptions

- Only the source is read. A path that a test computes for reading a file, any path that a Rust test reads at run time, a module that is only loaded for its effect by an
  import that the test does not use, and a matcher that a plugin of the runner adds are not seen. They can be declared.
- Reviews with inputs become stale more often. That is the purpose.
