# Tasks: Review of requirement changes

**Input**: Design documents from `/specs/008-review/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundational

- [x] T001 Compare with a merge base in src/git.rs (`req:review/fr-001#1`, `req:review/fr-002#1`)
- [x] T002 Look up requirements with their evidence in src/trace/requirements.rs (`req:review/fr-003#1`)

## Phase 2: User Story 1 - Notice a changed requirement (P1)

- [x] T003 [US1] Test the comparison and the kinds of change in tests/review.rs (`req:review/fr-001#1`, `req:review/fr-002#1`, `req:review/fr-004#1`)
- [x] T004 [US1] Match and compare requirements in src/review/mod.rs (`req:review/fr-004#1`)
- [x] T005 [US1] Show changes, advice and owners in src/review/report.rs (`req:review/fr-006#1`, `req:review/fr-007#1`)

## Phase 3: User Story 2 - Notice lost evidence (P1)

- [x] T006 [US2] Test needs and evidence in tests/review.rs (`req:review/fr-003#1`, `req:review/fr-005#1`)
- [x] T007 [US2] Compare the evidence in src/review/mod.rs (`req:review/fr-005#1`)

## Phase 4: Polish

- [x] T008 Describe the command in README.md, SECURITY.md and CONTRIBUTING.md
- [x] T009 Run it on merged pull requests of this repository

## Dependencies & Execution Order

Phases run in order.
