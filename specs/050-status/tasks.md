# Tasks: Where the project stands

**Input**: Design documents from `/specs/050-status/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - See where the project stands (P1)

- [x] T001 [US1] Test numbers, problems, steps and exit codes in tests/status.rs (`req:status/fr-001#1`, `req:status/fr-002#1`, `req:status/fr-003#1`, `req:status/fr-004#1`, `req:status/fr-005#1`, `req:status/fr-006#1`)
- [x] T002 [US1] Count in src/status/mod.rs (`req:status/fr-001#1`, `req:status/fr-002#1`, `req:status/fr-004#1`)
- [x] T003 [US1] Name problems and steps in src/status/problems.rs (`req:status/fr-003#1`, `req:status/fr-005#1`)
- [x] T004 [US1] Show the report in src/status/report.rs and add the command in src/cli/ (`req:status/fr-006#1`)

## Phase 2: User Story 2 - Understand one requirement (P1)

- [x] T005 [US2] Test the reasons in tests/status.rs (`req:status/fr-007#1`, `req:status/fr-008#1`)
- [x] T006 [US2] Explain one requirement in src/status/explain.rs (`req:status/fr-007#1`, `req:status/fr-008#1`)

## Phase 3: Polish

- [x] T007 Name `specknit status` first in assets/claude-md.md (`req:claude-md/fr-004#2`)
- [x] T008 Print the status in scripts/tasks/dogfood.sh, and describe both commands in docs/, SECURITY.md and CONTRIBUTING.md
- [x] T009 Show warnings and exemptions of the policy in src/status/ and test them in tests/status.rs (`req:status/fr-009#1`)

## Dependencies & Execution Order

Phases run in order.
