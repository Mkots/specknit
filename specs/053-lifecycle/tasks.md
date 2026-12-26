# Tasks: The history of requirements

**Input**: Design documents from `/specs/053-lifecycle/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundation

- [x] T001 Test the file and its rules, also for a baseline, in tests/lifecycle.rs (`req:lifecycle/fr-001#1`, `req:lifecycle/fr-002#1`)
- [x] T002 Read the file in src/lifecycle/mod.rs, and use its model in src/baseline/decisions.rs (`req:lifecycle/fr-001#1`, `req:lifecycle/fr-002#1`)

## Phase 2: User Story 1 - See a split as a split (P1)

- [x] T003 [US1] Test the review and that nothing is inherited in tests/lifecycle.rs (`req:lifecycle/fr-003#1`, `req:lifecycle/fr-004#2`)
- [x] T004 [US1] Put the changes of a record together in src/review/recorded.rs (`req:lifecycle/fr-003#1`)

## Phase 3: User Story 2 - Find out where a requirement went (P1)

- [x] T005 [US2] Test the query and deprecated requirements in tests/lifecycle.rs (`req:lifecycle/fr-005#1`, `req:lifecycle/fr-008#1`)
- [x] T006 [US2] Show the history in src/query/ (`req:lifecycle/fr-005#1`, `req:lifecycle/fr-008#1`)

## Phase 4: User Story 3 - Trust the records (P2)

- [x] T007 [US3] Test the findings and a shallow clone in tests/lifecycle.rs (`req:lifecycle/fr-006#1`, `req:lifecycle/fr-007#1`)
- [x] T008 [US3] Find broken records in src/lint/changes.rs, with the history from src/git.rs (`req:lifecycle/fr-006#1`, `req:lifecycle/fr-007#1`)

## Phase 5: Polish

- [x] T009 Record what became of three requirements in specs/006-runners/changes.toml
- [x] T010 Describe the file in docs/guides/history.md and the skill `specknit-specify`

## Phase 6: User Story 4 - Nobody deletes a requirement to get a pass (P1, issue 164)

- [x] T100 [US4] Test removals, renames, splits, the rule and the reports in tests/removed.rs (`req:lifecycle/fr-009#1`, `req:lifecycle/fr-010#1`, `req:lifecycle/fr-011#1`)
- [x] T101 [US4] Add the rule in src/policy/mod.rs and src/config/policy.rs (`req:lifecycle/fr-010#1`, `req:policy/fr-001#4`, `req:policy/fr-010#2`)
- [x] T102 [US4] Look for removed requirements and their records in src/gate/removed.rs and src/lifecycle/mod.rs (`req:lifecycle/fr-009#1`)
- [x] T103 [US4] Show them in src/gate/report.rs and assets/reports/gate.html (`req:lifecycle/fr-011#1`, `req:affected/fr-006#3`)
- [x] T104 [US4] Attack the gate with a deleted feature in tests/invariants/degradation.rs (`req:invariants/fr-003#2`)
- [x] T105 [US4] Describe the rule in docs/ and the skill `specknit-specify`

## Dependencies & Execution Order

Phases run in order.
