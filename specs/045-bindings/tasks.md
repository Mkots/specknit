# Tasks: Files that belong to a requirement

**Input**: Design documents from `/specs/045-bindings/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundation

- [x] T001 Test the file and its mistakes in tests/bindings.rs (`req:bindings/fr-001#1`)
- [x] T002 Read the file in src/bindings/mod.rs (`req:bindings/fr-001#1`)

## Phase 2: User Story 1 - A file that no tag can reach (P1)

- [x] T003 [US1] Test the selection on both sides, and that nothing is evidence in tests/bindings.rs (`req:bindings/fr-002#2`, `req:bindings/fr-003#1`)
- [x] T004 [US1] Look up changed files in src/review/mod.rs, and give the reason in src/impact/ and src/affected/ (`req:bindings/fr-002#2`)

## Phase 3: User Story 2 - Trust the bindings (P2)

- [x] T005 [US2] Test the findings and the outputs in tests/bindings.rs (`req:bindings/fr-004#1`, `req:bindings/fr-005#2`)
- [x] T006 [US2] Find what leads nowhere in src/lint/bindings.rs (`req:bindings/fr-004#1`)
- [x] T007 [US2] Show the bindings in src/context/brief/mod.rs (`req:bindings/fr-005#2`)

## Phase 4: Polish

- [x] T008 Bind skills, schemas and scripts of this repository in specs/
- [x] T009 Describe the file in docs/verification/gate.md

## Phase 5: Another binding

- [x] T010 Test a changed binding, and that a comment changes nothing in tests/bindings.rs (`req:bindings/fr-002#2`, `req:bindings/fr-005#2`)
- [x] T011 Compare the bindings in src/bindings/mod.rs and src/review/mod.rs, and give the reason in src/impact/ and src/affected/ (`req:bindings/fr-002#2`)

## Dependencies & Execution Order

Phases run in order.
