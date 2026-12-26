# Tasks: Traceability matrix

**Input**: Design documents from `/specs/017-matrix/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - See where a feature stands (P2)

- [x] T001 [US1] Test rows, gaps, results, approvals and the output in tests/matrix.rs (`req:matrix/fr-001#1`, `req:matrix/fr-002#1`, `req:matrix/fr-003#1`, `req:matrix/fr-004#1`, `req:matrix/fr-005#1`)
- [x] T002 [US1] Combine the sources in src/matrix/mod.rs (`req:matrix/fr-001#1`, `req:matrix/fr-002#1`, `req:matrix/fr-004#1`)
- [x] T003 [US1] Show the rows in src/matrix/report.rs and assets/reports/matrix.html (`req:matrix/fr-003#1`, `req:matrix/fr-005#1`)

## Phase 2: Polish

- [x] T005 Show the kinds of evidence of the gate in src/matrix/ and test them in tests/matrix.rs (`req:matrix/fr-006#1`)
- [x] T004 Describe the command in README.md, SECURITY.md and CONTRIBUTING.md

## Dependencies & Execution Order

Phases run in order.
