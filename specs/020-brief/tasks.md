# Tasks: Brief of a change

**Input**: Design documents from `/specs/020-brief/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - Start a fresh session (P1)

- [x] T001 [US1] Test subjects, rules, paths and evidence in tests/brief.rs (`req:brief/fr-001#1`, `req:brief/fr-002#1`, `req:brief/fr-003#1`, `req:brief/fr-004#1`)
- [x] T002 [US1] Accept loaded requirements in src/impact/mod.rs and src/matrix/mod.rs (`req:brief/fr-003#1`, `req:brief/fr-004#1`)
- [x] T003 [US1] Collect the parts in src/context/brief/mod.rs (`req:brief/fr-001#1`, `req:brief/fr-002#1`, `req:brief/fr-003#1`, `req:brief/fr-004#1`, `req:brief/fr-006#1`)
- [x] T004 [US1] Show them in src/context/brief/report.rs (`req:brief/fr-007#1`)

## Phase 2: User Story 2 - Take over a change (P1)

- [x] T005 [US2] Test a raised requirement since a base in tests/brief.rs (`req:brief/fr-004#1`, `req:brief/fr-006#1`)

## Phase 3: User Story 3 - Stay small (P2)

- [x] T006 [US3] Test limits in tests/brief.rs (`req:brief/fr-005#1`)
- [x] T007 [US3] Cut by importance in src/context/brief/limit.rs (`req:brief/fr-005#1`)

## Phase 4: Polish

- [x] T008 Test the way through an upgrade in tests/brief.rs, after 027 and 028 (`req:brief/sc-001#1`)
- [x] T009 Describe the command, a fresh session and the scope of specknit in README.md, SECURITY.md and CONTRIBUTING.md
- [x] T010 Add principle VII to .specify/memory/constitution.md


## Dependencies & Execution Order

Phases run in order.
