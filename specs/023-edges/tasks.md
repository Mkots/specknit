# Tasks: Missing edge cases

**Input**: Design documents from `/specs/023-edges/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 2 - Keep the decisions (P1)

- [x] T001 [US2] Test the withdrawals of issue 57 in tests/edges.rs (`req:edges/fr-003#1`, `req:edges/fr-004#1`, `req:edges/fr-005#1`, `req:edges/fr-006#1`, `req:edges/fr-007#1`)
- [x] T002 [US2] Write the template in assets/templates/edges-template.md and create the document in src/feature/mod.rs (`req:edges/fr-003#1`)
- [x] T003 [US2] Read the table in src/edges/table.rs with the parser of src/scenarios/table.rs (`req:edges/fr-003#1`)
- [x] T004 [US2] Join the decisions with the scenarios in src/edges/mod.rs (`req:edges/fr-004#1`, `req:edges/fr-006#1`, `req:edges/fr-007#1`)
- [x] T005 [US2] Show the cases in src/edges/report.rs and add the command in src/cli/args.rs (`req:edges/fr-005#1`)

## Phase 2: User Story 1 - Find what the requirements leave open (P1)

- [x] T006 [US1] Test the skill in tests/skills.rs and its installation in tests/edges.rs (`req:edges/fr-001#1`, `req:edges/fr-002#1`)
- [x] T007 [US1] Write assets/skills/specknit-edges/SKILL.md and install it in src/scaffold/skills.rs (`req:edges/fr-001#1`)

## Phase 3: User Story 3 - Carry accepted cases into the work (P2)

- [x] T008 [US3] Test the tasks of a case in tests/edges.rs and the texts in tests/skills.rs (`req:edges/fr-008#1`, `req:edges/fr-009#1`)
- [x] T009 [US3] Find the tasks in src/edges/mod.rs (`req:edges/fr-008#1`)
- [x] T010 [US3] Update the other skills in assets/skills/ (`req:edges/fr-009#1`)

## Phase 4: Polish

- [x] T011 Describe the command and the workflow in README.md, SECURITY.md and CONTRIBUTING.md
- [x] T012 Run the tests, `specknit lint`, `specknit trace` and `specknit verify`

## Dependencies & Execution Order

Phases run in order.
