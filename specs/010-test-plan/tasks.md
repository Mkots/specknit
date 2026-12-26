# Tasks: Focused test runs

**Input**: Design documents from `/specs/010-test-plan/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundational

- [x] T001 Read the workspace in src/workspace.rs (`req:test-plan/fr-001#1`)

## Phase 2: User Story 1 - Test what a change can break (P1)

- [x] T002 [US1] Test selection, scope and commands in tests/test_plan.rs (`req:test-plan/fr-001#1`, `req:test-plan/fr-002#3`, `req:test-plan/fr-003#1`, `req:test-plan/fr-004#1`)
- [x] T003 [US1] Select packages in src/test_plan/mod.rs (`req:test-plan/fr-002#3`, `req:test-plan/fr-003#1`)
- [x] T004 [US1] Suggest commands in src/test_plan/commands.rs (`req:test-plan/fr-004#1`)

## Phase 3: User Story 2 - Know what is still open (P1)

- [x] T005 [US2] Test partial and outdated results in tests/test_plan.rs (`req:test-plan/fr-005#1`, `req:test-plan/fr-006#1`)
- [x] T006 [US2] Inspect the reports in src/verify/inspection.rs (`req:test-plan/fr-005#1`)
- [x] T007 [US2] Show the plan in src/test_plan/report.rs (`req:test-plan/fr-006#1`)

## Phase 4: Polish

- [x] T008 Describe the command in README.md, SECURITY.md, CONTRIBUTING.md and examples/turborepo/README.md
- [x] T009 Run the suggested commands in the example

## Phase 5: Large projects (issue 172)

- [x] T010 Test which directories are searched in tests/test_plan.rs (`req:test-plan/fr-007#1`)
- [x] T011 Follow the patterns in src/workspace.rs (`req:test-plan/fr-007#1`)

## Dependencies & Execution Order

Phases run in order.
