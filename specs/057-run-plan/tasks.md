# Tasks: A plan that CI can run

**Input**: Design documents from `/specs/057-run-plan/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundational

- [x] T001 Read the tasks of Turborepo in src/workspace/turbo.rs (`impl:run-plan/fr-003-turbo#1`)
- [x] T002 Add `task` in src/config/file.rs, and show its change in src/policy_diff/settings.rs (`req:run-plan/fr-002#1`)

## Phase 2: User Story 1 - Parallel jobs for a pull request (P1)

- [x] T003 [US1] Test the plan, the mapping and the commands in tests/run_plan.rs (`req:run-plan/fr-001#1`, `req:run-plan/fr-002#1`, `req:run-plan/fr-003#1`)
- [x] T004 [US1] Make the units in src/test_plan/execution.rs (`req:run-plan/fr-001#1`, `req:run-plan/fr-003#1`)
- [x] T005 [US1] Use the named tasks in src/test_plan/commands.rs (`req:test-plan/fr-004#2`)

## Phase 3: User Story 2 - No green verdict from a small plan (P1)

- [x] T006 [US2] Test the plan together with the gate, full runs and empty plans in tests/run_plan.rs (`req:run-plan/fr-004#1`, `req:run-plan/fr-005#1`, `req:run-plan/fr-006#1`)
- [x] T007 [US2] Select the reports, and tell the states apart in src/test_plan/execution.rs (`req:run-plan/fr-004#1`, `req:run-plan/fr-005#1`)
- [x] T008 [US2] Name the part in the summaries in src/gate/report.rs (`req:run-plan/fr-006#1`)

## Phase 4: Polish

- [x] T009 Give examples/turborepo/ named tasks, a build and a workflow with jobs
- [x] T010 Run these jobs in clean checkouts, and compare them with a full run in scripts/ci/example-jobs.mjs
- [x] T011 Update docs/verification/focused-test-runs.md, docs/integrations/ci.md and docs/reference/configuration.md

## Dependencies & Execution Order

Phases run in order.
