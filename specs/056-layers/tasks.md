# Tasks: Layers of the code

**Input**: Design documents from `/specs/056-layers/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 2 - Know where code belongs (P1)

- [x] T001 [US2] Test the direction in tests/layers.rs (`req:layers/fr-002#1`)
- [x] T002 [US2] Move what a higher layer had to src/documents.rs and src/config/evaluators.rs, and let src/config/mod.rs read a trusted revision for src/approval/mod.rs (`req:layers/fr-002#1`)
- [x] T003 [US2] Group the modules in src/lib.rs (`req:layers/fr-002#1`)

## Phase 2: User Story 1 - Change something inside (P1)

- [x] T004 [US1] Test the interface in tests/layers.rs (`req:layers/fr-001#1`)
- [x] T005 [US1] Make the modules private, name what tests use in src/testing.rs, and remove what nobody uses (`req:layers/fr-001#1`)

## Phase 3: Polish

- [x] T006 Record the decision, and update the module map in CONTRIBUTING.md
- [x] T007 Compare the output of both versions, and run the tests, `specknit lint` and `specknit trace`

## Dependencies & Execution Order

Phases run in order.
