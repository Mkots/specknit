# Tasks: Requirements of an existing application

**Input**: Design documents from `/specs/034-extract/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - Describe what an application does (P1)

- [x] T001 Create the application and its analysis in tests/fixtures/rewrite/ (`req:extract/fr-001#1`, `req:extract/fr-002#1`)
- [x] T002 Test the text of the skill in tests/extract.rs (`req:extract/fr-001#1`, `req:extract/fr-002#1`)
- [x] T003 Write assets/skills/specknit-extract/SKILL.md (`req:extract/fr-001#1`, `req:extract/fr-002#1`)

## Phase 2: User Story 2 - Review what was found (P1)

- [x] T004 Test the ledger and the inventory in tests/extract.rs (`req:extract/fr-003#1`, `req:extract/fr-004#1`, `req:extract/fr-005#1`, `req:extract/fr-006#1`)
- [x] T005 Read both tables in src/extract/ledger.rs (`req:extract/fr-003#1`)
- [x] T006 Compare them with the requirements in src/extract/mod.rs (`req:extract/fr-004#1`, `req:extract/fr-005#1`)
- [x] T007 Show the result in src/extract/report.rs (`req:extract/fr-006#1`)

## Phase 3: Polish

- [x] T008 Describe the workspaces in README.md

## Dependencies & Execution Order

Phases run in order.
