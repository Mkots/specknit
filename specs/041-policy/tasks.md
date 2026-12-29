# Tasks: Verification policies

**Input**: Design documents from `/specs/041-policy/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundation

- [x] T001 Describe the rules and levels in src/policy/mod.rs (`req:policy/fr-001#2`)
- [x] T002 Read and combine the settings in src/config/policy.rs (`req:policy/fr-002#1`, `req:policy/fr-003#1`, `req:policy/fr-010#1`)

## Phase 2: User Story 1 - Know what a pass demanded (P1)

- [x] T003 [US1] Test levels, rules and profiles in tests/policy.rs (`req:policy/fr-001#2`, `req:policy/fr-002#1`, `req:policy/fr-003#1`, `req:policy/fr-004#1`, `req:policy/fr-005#1`, `req:policy/fr-008#1`, `req:policy/fr-009#1`, `req:policy/fr-010#1`)
- [x] T004 [US1] Hold the rules against the evaluation in src/gate/obligations.rs and src/gate/mod.rs (`req:policy/fr-004#1`, `req:policy/fr-005#1`, `req:gate/fr-007#2`)
- [x] T005 [US1] Show the policy in src/gate/report.rs, assets/reports/gate.html and src/check.rs (`req:policy/fr-008#1`, `req:policy/fr-009#1`)

## Phase 3: User Story 2 - Leave something out for a reason (P1)

- [x] T006 [US2] Test exemptions in tests/policy.rs (`req:policy/fr-006#1`, `req:policy/fr-007#1`)
- [x] T007 [US2] Apply and judge exemptions in src/gate/obligations.rs (`req:policy/fr-006#1`, `req:policy/fr-007#1`)

## Phase 4: Polish

- [x] T008 Use a policy in specknit.toml, and describe it in docs/verification/policies.md and CONTRIBUTING.md
- [x] T009 Add the rule about joint changes in src/policy/mod.rs, see [061-joint-change](../061-joint-change/tasks.md) (`req:policy/fr-001#5`)

## Dependencies & Execution Order

Phases run in order.
