# Tasks: Start in an existing project

**Input**: Design documents from `/specs/052-adoption/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - Start without specifying everything (P1)

- [x] T001 [US1] Test the record, the modes, the gate and the setting in tests/adoption.rs (`req:adoption/fr-001#1`, `req:adoption/fr-002#1`, `req:adoption/fr-003#1`, `req:adoption/fr-007#1`)
- [x] T002 [US1] Read, write and compare the record in src/adoption/record.rs (`req:adoption/fr-001#1`, `req:adoption/fr-002#1`)
- [x] T003 [US1] Excuse in src/gate/adoption.rs what is recorded (`req:adoption/fr-003#1`)
- [x] T004 [US1] Turn it on with `init --existing` in src/scaffold/setup.rs (`req:adoption/fr-007#1`, `req:adoption/fr-008#1`)

## Phase 2: User Story 2 - Never fall back (P1)

- [x] T005 [US2] Test that the record only shrinks, and the numbers, in tests/adoption.rs (`req:adoption/fr-004#1`, `req:adoption/fr-005#1`, `req:adoption/fr-006#1`)
- [x] T006 [US2] Take closed gaps out in src/adoption/mod.rs and src/gate/adoption.rs (`req:adoption/fr-004#1`)
- [x] T007 [US2] Show the numbers in src/adoption/report.rs (`req:adoption/fr-005#1`, `req:adoption/fr-006#1`)

## Phase 3: Polish

- [x] T008 Write docs/guides/existing-project.md and follow it in tests/adoption.rs (`req:adoption/fr-009#1`)
- [x] T009 Record the gaps of this repository, and use them in scripts/tasks/dogfood.sh

## Dependencies & Execution Order

Phases run in order.
