# Tasks: A baseline and what became of it

**Input**: Design documents from `/specs/035-baseline/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - Freeze what was reviewed (P1)

- [x] T001 Test the creation in tests/baseline.rs (`req:baseline/fr-001#1`, `req:baseline/fr-002#1`, `req:baseline/fr-003#1`)
- [x] T002 Store and restore the documents in src/baseline/snapshot.rs (`req:baseline/fr-001#1`, `req:baseline/fr-003#1`)
- [x] T003 Ask the ledger in src/baseline/mod.rs (`req:baseline/fr-002#1`)

## Phase 2: User Story 2 - See every difference (P1)

- [x] T004 Test the comparison in tests/baseline.rs (`req:baseline/fr-004#1`, `req:baseline/fr-005#1`, `req:baseline/fr-006#1`, `req:baseline/fr-007#1`)
- [x] T005 Read the decisions in src/baseline/decisions.rs (`req:baseline/fr-005#1`)
- [x] T006 Classify the requirements in src/baseline/mod.rs (`req:baseline/fr-004#1`, `req:baseline/fr-006#1`, `req:baseline/fr-007#1`)

## Phase 3: Polish

- [x] T007 Describe it in README.md

## Dependencies & Execution Order

Phases run in order.
