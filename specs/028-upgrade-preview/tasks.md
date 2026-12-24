# Tasks: Preview of an upgrade

**Input**: Design documents from `/specs/028-upgrade-preview/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - Look before the upgrade (P1)

- [x] T001 [US1] Test the list and the untouched directory in tests/upgrade_preview.rs (`req:upgrade-preview/fr-001#1`, `req:upgrade-preview/fr-003#1`, `req:upgrade-preview/fr-004#1`)
- [x] T002 [US1] Separate the plan from its execution in src/scaffold/init.rs (`req:upgrade-preview/fr-001#1`, `req:upgrade-preview/fr-003#1`, `req:upgrade-preview/fr-004#1`)

## Phase 2: User Story 2 - Take over a change by hand (P2)

- [x] T003 [US2] Test the differences in tests/upgrade_preview.rs (`req:upgrade-preview/fr-002#1`)
- [x] T004 [US2] Compare in src/scaffold/preview.rs (`req:upgrade-preview/fr-002#1`)

## Phase 3: Polish

- [x] T005 Describe upgrades in README.md and SECURITY.md


## Dependencies & Execution Order

Phases run in order.
