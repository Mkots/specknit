# Tasks: Monorepos

**Input**: Design documents from `/specs/007-monorepo/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - One specification for all packages (P1)

**Goal**: Every directory gives the same answer.

- [x] T001 [US1] Add the workspace in examples/turborepo/
- [x] T002 [US1] Test lint, trace and check in the packages in tests/monorepo.rs (`req:monorepo/fr-001#1`)
- [x] T003 [US1] Test the trace of one feature in tests/monorepo.rs (`req:monorepo/fr-002#1`)
- [x] T004 [US1] Tag the search for the root in src/project.rs (`req:monorepo/fr-001#1`)
- [x] T005 [US1] Tag the view of one feature in src/trace.rs (`req:monorepo/fr-002#1`)

## Phase 2: User Story 2 - Trust the results of all packages (P1)

**Goal**: One report over the results of all packages.

- [x] T006 [US2] List the test reports in examples/turborepo/specknit.toml (`req:monorepo/fr-004#1`)
- [x] T007 [US2] Test passed, failed, missing and outdated reports in tests/monorepo.rs (`req:monorepo/fr-004#1`)
- [x] T008 [US2] Run the example in .github/workflows/ci.yml

## Phase 3: User Story 3 - Notice generated files (P2)

**Goal**: Traced generated files are named.

- [x] T009 [US3] Test ignored and traced generated files in tests/monorepo.rs (`req:monorepo/fr-003#1`)
- [x] T010 [US3] Name their directories in src/check.rs (`req:monorepo/fr-003#1`)

## Phase 4: Polish

- [x] T011 Describe monorepos in README.md and examples/turborepo/README.md
- [x] T012 Run the tests, `specknit lint`, `specknit trace` and `specknit verify` until all four pass

## Dependencies & Execution Order

Phases run in order. Within a story, the tests come before the implementation.
