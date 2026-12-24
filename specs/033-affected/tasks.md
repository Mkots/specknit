# Tasks: Check only what a change affects

**Input**: Design documents from `/specs/033-affected/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundation

- [ ] T001 Follow what code and tests rely on in src/affected/reach.rs (`req:affected/fr-002#1`)
- [ ] T002 Leave out reports of other packages in src/verify/reports.rs (`req:affected/fr-008#1`)

## Phase 2: User Story 1 - A fast gate for a pull request (P1)

- [ ] T003 [US1] Test the selection, the plan and the reports in tests/affected.rs (`req:affected/fr-001#1`, `req:affected/fr-002#1`, `req:affected/fr-003#1`, `req:affected/fr-004#1`, `req:affected/fr-007#1`, `req:affected/fr-008#1`)
- [ ] T004 [US1] Select requirements in src/affected/mod.rs (`req:affected/fr-002#1`, `req:affected/fr-003#1`)
- [ ] T005 [US1] Evaluate the selection in src/gate/ (`req:affected/fr-001#1`, `req:affected/fr-004#1`)
- [ ] T006 [US1] Use the selection in src/test_plan/mod.rs (`req:affected/fr-007#1`)

## Phase 3: User Story 2 - No defect hides behind the selection (P1)

- [ ] T007 [US2] Compare both modes defect by defect in tests/affected.rs (`req:affected/fr-004#1`, `req:affected/fr-005#1`, `req:affected/fr-006#1`)
- [ ] T008 [US2] Evaluate everything in doubt in src/affected/mod.rs (`req:affected/fr-005#1`, `req:affected/fr-006#1`)

## Phase 4: Polish

- [ ] T009 Add the benchmark in benches/gate.rs and mise.toml
- [ ] T010 Describe the scope, the fallbacks and CI in README.md and examples/turborepo/

## Dependencies & Execution Order

Phases run in order.
