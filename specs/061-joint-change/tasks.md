# Tasks: Code and test changed together

**Input**: Design documents from `/specs/061-joint-change/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundational

- [x] T001 Read the code and the test at a tag in src/inputs/places.rs, src/inputs/rust.rs and src/sources/javascript/module.rs (`req:joint-change/fr-002#1`, `req:joint-change/fr-003#1`)

## Phase 2: User Story 1 - See that a test followed the code (P1)

- [x] T002 [US1] Compare both sides in src/impact/joint/sides.rs (`req:joint-change/fr-002#1`, `req:joint-change/fr-003#1`, `req:joint-change/fr-005#1`)
- [x] T003 [US1] Name the pairs and the other reasons in src/impact/joint/mod.rs and src/impact/joint/scenarios.rs (`req:joint-change/fr-001#1`, `req:joint-change/fr-004#1`)
- [x] T004 [US1] Show them in src/impact/joint/report.rs, src/impact/report.rs and src/gate/report.rs (`req:joint-change/fr-006#1`)
- [x] T005 [US1] Test pairs, reasons and doubts in tests/joint_change.rs (`req:joint-change/fr-001#1`, `req:joint-change/fr-002#1`, `req:joint-change/fr-003#1`, `req:joint-change/fr-004#1`, `req:joint-change/fr-005#1`, `req:joint-change/fr-006#1`)

## Phase 3: User Story 2 - Demand a review of such changes (P2)

- [x] T006 [US2] Add the rule in src/policy/mod.rs, src/config/policy.rs and src/gate/joint.rs (`req:joint-change/fr-007#1`, `req:policy/fr-001#5`)
- [x] T007 [US2] Test the rule in tests/joint_change.rs and tests/policy.rs (`req:joint-change/fr-007#1`, `req:policy/fr-001#5`)

## Phase 4: Polish

- [x] T008 Describe it in docs/verification/joint-changes.md, docs/verification/policies.md, docs/verification/gate.md and docs/guides/changes.md

## Dependencies & Execution Order

Phases run in order.
