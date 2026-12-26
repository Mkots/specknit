# Feature Specification: Layers of the code

**Feature Branch**: `056-layers`

**Created**: 2026-12-26

**Status**: Implemented

**Input**: User description: "Shrink the public API and separate the layers" (issue 111)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Change something inside (Priority: P1)

A contributor renames a function of the trace. The compiler shows everyone who uses it, and says if nobody does. No other project can rely on it.

**Why this priority**: With everything public, the compiler never says that code is dead.

**Independent Test**: Make a module public, and see the check fail.

**Acceptance Scenarios**:

1. **Given** a function that nobody uses any more, **When** the project is built, **Then** the compiler names it.
2. **Given** a new public module, **When** the tests run, **Then** they fail until somebody makes it a part of the interface on purpose.

---

### User Story 2 - Know where code belongs (Priority: P1)

A contributor lets the trace use the settings of a command. Later, neither of them can be understood or tested without the other.

**Independent Test**: Use a command in the trace, and see the check fail.

**Acceptance Scenarios**:

1. **Given** a module that uses one of a higher layer, **When** the tests run, **Then** they fail and name the file, both modules and their layers.
2. **Given** a new module without a layer, **When** the tests run, **Then** they fail and name it.

### Edge Cases

- A module is used in the middle of an expression or inside a macro, and not imported.
- A comment names a module of a higher layer.
- Two modules of one layer use each other.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: A small interface

`req:layers/fr-001#1`

The library MUST only show how to run the program, with its own or with other test runners, and the errors of that. What the tests and
benchmarks of this repository need besides MUST be named item by item in a module of its own.

Needs: impl, test

#### FR-002: One direction

`req:layers/fr-002#1`

Each module MUST belong to one layer, and use only modules of the same layer and of lower ones. These are the layers, from the bottom to the top:

| Layer | Holds |
|---|---|
| Foundation | errors, names, files, and what a report is |
| Adapters | Git, test runners, languages, and where reports go |
| Domain | what a project can write down, and the rules for it |
| Engine | one view of a project, with its trace and its evidence |
| Application | the commands, and the settings that they share |
| Presentation | the command line |

Needs: impl, test

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- The text, the JSON and the exit codes of all commands are those of the version before.

## Assumptions

- The interface makes no promise to stay compatible. That is a question for 1.0.
- Modules of one layer can use each other in a circle. Many commands of the application layer do.
- flashtrace is used by `trace` and `lint`, as the constitution demands, and gets no adapter of its own.
