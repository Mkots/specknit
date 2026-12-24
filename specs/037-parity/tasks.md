# Tasks: Two systems compared

**Input**: Design documents from `/specs/037-parity/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - Find what differs by accident (P2)

- [x] T001 Test both environments in tests/parity.rs (`req:parity/fr-001#1`, `req:parity/fr-002#1`, `req:parity/fr-003#1`, `req:parity/fr-004#1`, `req:parity/fr-005#1`)
- [x] T002 Read the environments in src/config/ (`req:parity/fr-001#1`)
- [x] T003 Hold the results against both sides in src/parity/mod.rs (`req:parity/fr-002#1`, `req:parity/fr-003#1`, `req:parity/fr-004#1`)
- [x] T004 Show the reasons in src/parity/report.rs (`req:parity/fr-005#1`)

## Phase 2: Polish

- [x] T005 Describe it in README.md

## Dependencies & Execution Order

Phases run in order.
