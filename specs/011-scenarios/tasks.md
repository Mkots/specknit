# Tasks: Acceptance scenarios for the web

**Input**: Design documents from `/specs/011-scenarios/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 2 - Think of the outcomes that are easy to forget (P2)

- [x] T001 [US2] Write the template in assets/templates/scenarios-template.md and create the document in src/feature/mod.rs (`req:scenarios/fr-001#1`)
- [x] T002 [US2] Use it in assets/skills/ and test that in tests/skills.rs (`req:scenarios/fr-007#1`)

## Phase 2: User Story 1 - See which outcomes have evidence (P2)

- [x] T003 [US1] Test a checkout across packages in tests/scenarios.rs (`req:scenarios/fr-001#1`, `req:scenarios/fr-002#1`, `req:scenarios/fr-003#1`, `req:scenarios/fr-004#1`, `req:scenarios/fr-005#1`, `req:scenarios/fr-006#1`)
- [x] T004 [US1] Read the table in src/scenarios/table.rs (`req:scenarios/fr-002#1`)
- [x] T005 [US1] Join it with the evidence in src/scenarios/mod.rs (`req:scenarios/fr-003#1`, `req:scenarios/fr-004#1`, `req:scenarios/fr-005#1`)
- [x] T006 [US1] Show the view in src/scenarios/report.rs (`req:scenarios/fr-006#1`)

## Phase 3: Polish

- [x] T007 Describe the command in README.md, SECURITY.md and CONTRIBUTING.md

## Dependencies & Execution Order

Phases run in order.
