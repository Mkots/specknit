# Tasks: Detect stale reviews of scenarios

**Input**: Design documents from `/specs/024-scenario-review/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundation

- [x] T001 Return the source of a tagged test in src/runners/rust_tests.rs and src/runners/js_tests/, and test it in tests/scenario_review.rs (`req:scenario-review/fr-004#1`)
- [x] T002 Read the setting in src/config/ and show it in src/check.rs (`req:scenario-review/fr-006#1`)

## Phase 2: User Story 2 - Record what was reviewed (P1)

- [x] T003 [US2] Test selection, preview and record in tests/scenario_review.rs (`req:scenario-review/fr-001#1`, `req:scenario-review/fr-002#1`, `req:scenario-review/fr-003#1`, `req:scenario-review/fr-009#1`)
- [x] T004 [US2] Build the snapshot in src/scenarios/snapshot.rs and store it in src/scenarios/record.rs (`req:scenario-review/fr-003#1`, `req:scenario-review/fr-009#1`)
- [x] T005 [US2] Select, show and confirm in src/scenarios/approve.rs and src/cli/ (`req:scenario-review/fr-001#1`, `req:scenario-review/fr-002#1`)

## Phase 3: User Story 1 - Notice that a reviewed test was weakened (P1)

- [x] T006 [US1] Test the states, the setting and signed records in tests/scenario_review.rs (`req:scenario-review/fr-005#1`, `req:scenario-review/fr-006#1`, `req:scenario-review/fr-007#1`)
- [x] T007 [US1] Compare and show the state in src/scenarios/ (`req:scenario-review/fr-005#1`, `req:scenario-review/fr-006#1`, `req:scenario-review/fr-007#1`)
- [x] T008 [US1] Raise the rule for shared tests in specs/011-scenarios/spec.md (`req:scenarios/fr-004#3`)

## Phase 4: Polish

- [x] T009 Tell the agents what they may do in assets/skills/ and test that in tests/skills.rs (`req:scenario-review/fr-008#1`)
- [x] T010 Describe the command, the setting and the migration in README.md, SECURITY.md, CONTRIBUTING.md and assets/templates/scenarios-template.md

## Dependencies & Execution Order

Phases run in order.
