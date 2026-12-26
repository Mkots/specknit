# Feature Specification: Files that belong to a requirement

**Feature Branch**: `045-bindings`

**Created**: 2026-12-26

**Status**: Implemented

**Input**: User description: "Declare which files and inputs belong to a requirement" (issue 112)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A file that no tag can reach (Priority: P1)

A registration form gets its fields from a JSON file of a CMS. The file has no place for a tag, and no import leads to it. A developer
binds it to the requirement. When someone changes it, the gate evaluates the requirement, and the reason names the binding.

**Why this priority**: It is the reason for the feature.

**Independent Test**: Bind a file of an unrelated package to a requirement, change the file, and run `specknit gate --base main`.

**Acceptance Scenarios**:

1. **Given** a bound file, **When** it changes, is deleted or is new, **Then** its requirement is selected, with the binding as the reason.
2. **Given** a requirement without code or a test, **When** files are bound to it, **Then** it is still missing both, and an unmodified
   `flashtrace` says the same as before.

---

### User Story 2 - Trust the bindings (Priority: P2)

A maintainer wants to know about bindings that lead nowhere, and wants to see whether an output shows a link of the trace or a claim.

**Why this priority**: A binding that nobody maintains is worse than none, because people rely on it.

**Independent Test**: Rename a bound directory and run `specknit lint`.

**Acceptance Scenarios**:

1. **Given** a pattern that fits no file or a requirement that does not exist, **When** `specknit lint` runs, **Then** it names the line.

### Edge Cases

- The change adds or removes the binding together with the file.
- The change removes the binding, and the file changes later.
- The bindings of the base are broken, and the change repairs them.
- A bound file is a document, or is ignored by Git.
- Several bindings have the same file or the same requirement.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: The file of a feature

`req:bindings/fr-001#1`

A feature MUST be able to have a `bindings.toml` next to `spec.md`, with a list of tables `bindings`. Each has `requirements`, by their number in
the feature or by their whole ID and without a revision, and patterns of files in `implementation`, `inputs` or both. A file that cannot be
understood is an error with its line, exit code `2`, for each command that uses it.

Needs: impl, test

#### FR-002: A reason to look

`req:bindings/fr-002#2`

A change of a bound file MUST select its requirements in `gate --base` and `tests --base`, count as a change of them in `impact` and
`context --brief`, and be shown with a changed requirement in `review`. The bindings of the working tree and of the base count. If those of the
base cannot be read, `gate` and `tests` take the whole project. A binding that only one of both sides has MUST select its requirement in the same commands, with a reason that names the
file with the binding, because a file that nobody binds any more is not looked at later. Comments, the order and the place of a binding do not
matter. A binding never makes a selection smaller.

Needs: impl, test, req:affected/fr-002#*, req:impact/fr-002#*

#### FR-003: No evidence

`req:bindings/fr-003#1`

A binding MUST NOT change what `trace`, `verify`, `matrix`, `query`, a full `gate` or an unmodified `flashtrace` says. This is what no code
does, so only a test shows it.

Needs: test

#### FR-004: Bindings that lead nowhere

`req:bindings/fr-004#1`

`specknit lint` MUST report a `bindings.toml` that cannot be understood and a requirement that does not exist as errors with the rule
`broken-binding`, and a pattern without a file as a warning with the rule `dead-pattern`. Files that `.gitignore` or `.ignore` hides do not
count.

Needs: impl, test

#### FR-005: Kinds of relations

`req:bindings/fr-005#2`

Every output with a reason or a file of a requirement MUST keep apart a link of the trace, ownership by a binding, a dependency, and what was
executed. A reason because of a binding has the kind `bound`, the relation `ownership` or `dependency`, the pattern and the file that
declares it. If the binding itself is another one, the kind is `binding`, and `change` says `added` or `removed`. The brief about a requirement shows its bindings apart from its code, as a claim.

Needs: impl, test, req:brief/fr-004#*

### Key Entities

- **Binding**: the claim of a person that files belong to requirements.
- **Ownership**: the file is a part of the implementation.
- **Dependency**: the implementation or its tests rely on the file.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- This repository binds the skills, the schema of the reports and the scripts that no tag reaches.

## Assumptions

- Paths start at the root of the project, with the patterns of the other settings.
- A changed input makes neither a review stale nor a result too old. For that, there is `[[scenarios.inputs]]`.
- Finding such relations at run time is out of scope.
- `context` without `--brief` stays as it is: it is about tasks, which name their files.
