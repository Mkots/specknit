# Tasks: What a change of a file means

**Input**: Design documents from `/specs/044-impact-inputs/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - Content that the application reads (P1)

- [x] T001 [US1] Test Markdown that is loaded at run time in tests/affected.rs (`req:impact-inputs/fr-001#1`)
- [x] T002 [US1] Give each file a kind in src/impact/settings.rs (`req:impact-inputs/fr-001#1`)
- [x] T003 [US1] Use the kind in src/affected/mod.rs, src/test_plan/mod.rs and src/impact/mod.rs (`req:impact-inputs/fr-001#1`)

## Phase 2: User Story 2 - Say what the name does not (P2)

- [x] T004 [US2] Test each declaration, conflicts and reasons in tests/affected.rs (`req:impact-inputs/fr-002#1`, `req:impact-inputs/fr-003#1`, `req:impact-inputs/fr-004#1`)
- [x] T005 [US2] Read the table `[impact]` in src/config/file.rs (`req:config/fr-008#1`)
- [x] T006 [US2] Evaluate everything for a global input, and name declarations in src/affected/mod.rs (`req:impact-inputs/fr-003#1`, `req:impact-inputs/fr-004#1`)

## Phase 3: Polish

- [x] T007 Classify the files of this repository in specknit.toml
- [x] T008 Describe the table in README.md

## Dependencies & Execution Order

Phases run in order.
