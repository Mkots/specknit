# Tasks: Old tests on new code

**Input**: Design documents from `/specs/065-replay/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 2 - Let CI run the tests (P1)

- [x] T001 [US2] Name the pairs, the commits and the files of the base in src/replay/plan.rs (`req:replay/fr-001#1`)
- [x] T002 [US2] Leave out what no run can answer in src/replay/plan.rs and src/inputs/javascript/mod.rs (`req:replay/fr-002#1`)
- [x] T003 [US2] Read the reports and refuse those of other files in src/replay/runs.rs (`req:replay/fr-003#1`)
- [x] T004 [US2] Test the plan and the refusals in tests/replay.rs (`req:replay/fr-001#1`, `req:replay/fr-002#1`, `req:replay/fr-003#1`)

## Phase 2: User Story 1 - Learn whether the behaviour changed (P1)

- [x] T005 [US1] Say what three results mean in src/replay/answer.rs and src/replay/runs.rs (`req:replay/fr-004#1`, `req:replay/fr-005#1`, `req:replay/fr-006#1`, `req:replay/fr-007#1`)
- [x] T006 [US1] Test the answers in tests/replay.rs (`req:replay/fr-004#1`, `req:replay/fr-005#1`, `req:replay/fr-006#1`, `req:replay/fr-007#1`)

## Phase 3: Polish

- [x] T007 Run it for real in examples/turborepo/scripts/replay.mjs and scripts/ci/example-jobs.mjs
- [x] T008 Use it for the npm packages in scripts/ci/replay.sh and .github/workflows/ci.yml
- [x] T009 Describe it in docs/verification/old-tests.md

## Dependencies & Execution Order

Phases run in order.
