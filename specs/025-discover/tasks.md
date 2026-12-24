# Tasks: Find the specification for a change

**Input**: Design documents from `/specs/025-discover/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - Where does this belong? (P1)

- [x] T001 [US1] Create the project and the cases in tests/fixtures/discover/ (`req:discover/fr-003#1`)
- [x] T002 [US1] Test the skill in tests/discover.rs (`req:discover/fr-001#1`, `req:discover/fr-003#1`, `req:discover/fr-004#1`)
- [x] T003 [US1] Write assets/skills/specknit-discover/SKILL.md (`req:discover/fr-003#1`, `req:discover/fr-004#1`)
- [x] T004 [US1] Install it in src/scaffold/skills.rs (`req:discover/fr-001#1`)

## Phase 2: User Story 2 - What is this file for? (P2)

- [x] T005 [US2] Test the commands on the fixture in tests/discover.rs (`req:discover/fr-002#1`)
- [x] T006 [US2] Describe them in assets/skills/specknit-discover/SKILL.md (`req:discover/fr-002#1`)

## Phase 3: Polish

- [x] T007 Refer to the skill in assets/skills/specknit-converge/SKILL.md (`req:discover/fr-004#1`)
- [x] T008 Describe it in README.md

## Dependencies & Execution Order

Phases run in order.
