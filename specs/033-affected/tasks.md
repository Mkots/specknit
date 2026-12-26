# Tasks: Check only what a change affects

**Input**: Design documents from `/specs/033-affected/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundation

- [x] T001 Follow what code and tests rely on in src/affected/reach.rs (`req:affected/fr-002#2`, `req:affected/fr-009#1`)
- [x] T002 Leave out reports of other packages in src/verify/reports.rs (`req:affected/fr-008#1`)

## Phase 2: User Story 1 - A fast gate for a pull request (P1)

- [x] T003 [US1] Test the selection, the plan and the reports in tests/affected.rs (`req:affected/fr-001#1`, `req:affected/fr-002#2`, `req:affected/fr-003#1`, `req:affected/fr-004#1`, `req:affected/fr-007#1`, `req:affected/fr-008#1`, `req:affected/fr-009#1`)
- [x] T004 [US1] Select requirements in src/affected/mod.rs (`req:affected/fr-002#2`, `req:affected/fr-003#1`)
- [x] T005 [US1] Evaluate the selection in src/gate/ (`req:affected/fr-001#1`, `req:affected/fr-004#1`)
- [x] T006 [US1] Use the selection in src/test_plan/mod.rs (`req:affected/fr-007#1`)

## Phase 3: User Story 2 - No defect hides behind the selection (P1)

- [x] T007 [US2] Compare both modes defect by defect in tests/affected.rs (`req:affected/fr-004#1`, `req:affected/fr-005#2`, `req:affected/fr-006#3`)
- [x] T008 [US2] Evaluate everything in doubt in src/affected/mod.rs (`req:affected/fr-005#2`, `req:affected/fr-006#3`)

## Phase 4: Polish

- [x] T009 Add the benchmark in benches/gate.rs and mise.toml
- [x] T010 Describe the scope, the fallbacks and CI in README.md and examples/turborepo/

## Phase 5: Tell nothing from everything (issue 106)

- [x] T100 Test both kinds of a pass in every form of the report in tests/affected.rs (`req:affected/fr-006#3`)
- [x] T101 Add the field and the label in src/gate/report.rs and src/publish/ (`req:affected/fr-006#3`)
- [x] T102 Test the rule for chosen files in both directions in tests/affected.rs (`req:affected/fr-010#1`)
- [x] T103 Refuse an empty evaluation in src/gate/scope.rs, with the setting in src/config/ (`req:affected/fr-010#1`)
- [x] T104 Use the rule for this repository in specknit.toml and scripts/tasks/dogfood.sh

## Dependencies & Execution Order

Phases run in order.
