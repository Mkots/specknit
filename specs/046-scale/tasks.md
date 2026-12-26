# Tasks: Large repositories

**Input**: Design documents from `/specs/046-scale/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundation

- [x] T001 Generate workspaces from a size in tests/common/scale.rs (`req:scale/fr-001#1`, `req:scale/fr-002#1`)
- [x] T002 Count, time and stop an evaluation in tests/common/measure.rs (`req:scale/fr-003#1`, `req:scale/fr-005#1`)

## Phase 2: User Story 1 - Know the limits (P1)

- [x] T003 [US1] Test the sizes, the counts and the limit in tests/scale.rs (`req:scale/fr-001#1`, `req:scale/fr-002#1`, `req:scale/fr-003#1`, `req:scale/fr-005#1`)
- [x] T004 [US1] Measure a size or a directory in benches/gate.rs and mise.toml (`req:scale/fr-001#1`)
- [x] T005 [US1] Publish the results, the profile and the limits in benches/README.md

## Phase 3: User Story 2 - Notice when it gets slower (P1)

- [x] T006 [US2] Hold the size Small against the budget in tests/scale.rs (`req:scale/fr-004#1`)

## Phase 4: Polish

- [x] T007 Update README.md and CONTRIBUTING.md
- [x] T008 Run the tests, `specknit lint` and `specknit trace`

## Phase 5: User Story 3 - A verdict in a large repository (P1)

- [x] T009 [US3] Test how the counts grow in tests/scale.rs, and several tags in tests/gate.rs (`req:scale/fr-006#1`, `req:scale/fr-007#1`)
- [x] T010 [US3] Read each report once in src/verify/reports.rs and src/runners/specknit.rs (`req:scale/fr-006#1`)
- [x] T011 [US3] Find out once what became of a file in src/verify/freshness.rs (`req:scale/fr-006#1`)
- [x] T012 [US3] Ask only the sources around a file, and keep the last parsed file, in src/verify/matching.rs and src/runners/ (`req:scale/fr-006#1`)
- [x] T013 [US3] Look up tags by ID in src/verify/inspection.rs, src/gate/mod.rs, src/scenarios/ and src/affected/mod.rs (`req:scale/fr-007#1`)
- [x] T014 [US3] Compare the output of both versions, lower the budget in tests/scale.rs, and publish the new results in benches/README.md

## Dependencies & Execution Order

Phases run in order.
