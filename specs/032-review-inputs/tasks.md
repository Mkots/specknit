# Tasks: Reviews that know what a test relies on

**Input**: Design documents from `/specs/032-review-inputs/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundation

- [x] T001 Build the set of inputs in src/inputs/mod.rs and src/inputs/files.rs (`req:review-inputs/fr-001#1`, `req:review-inputs/fr-002#1`, `req:review-inputs/fr-005#1`)

## Phase 2: User Story 1 - Notice an assertion that got lost in a helper (P1)

- [x] T002 [US1] Test inputs of both languages in tests/review_inputs.rs (`req:review-inputs/fr-001#1`, `req:review-inputs/fr-002#1`, `req:review-inputs/fr-003#1`, `req:review-inputs/fr-004#1`, `req:review-inputs/fr-009#1`, `req:review-inputs/fr-010#1`, `req:review-inputs/fr-011#1`)
- [x] T003 [US1] Read modules and resolve imports in src/inputs/javascript/ (`req:review-inputs/fr-003#1`, `req:review-inputs/fr-009#1`, `req:review-inputs/fr-010#1`, `req:review-inputs/fr-011#1`)
- [x] T004 [US1] Follow items and modules in src/inputs/rust.rs (`req:review-inputs/fr-004#1`)
- [x] T005 [US1] Store and compare the inputs in src/scenarios/ (`req:review-inputs/fr-007#1`, `req:review-inputs/fr-008#1`)

## Phase 3: User Story 2 - Know where the view ends (P1)

- [x] T006 [US2] Test doubt, declarations and old records in tests/review_inputs.rs (`req:review-inputs/fr-005#1`, `req:review-inputs/fr-006#1`, `req:review-inputs/fr-007#1`, `req:review-inputs/fr-008#1`)
- [x] T007 [US2] Read the declarations in src/config/ (`req:review-inputs/fr-005#1`)
- [x] T008 [US2] Give the reasons in src/scenarios/review.rs (`req:review-inputs/fr-006#1`)

## Phase 4: Polish

- [x] T009 Raise the rules for the record in specs/024-scenario-review/spec.md (`req:scenario-review/fr-003#2`, `req:scenario-review/fr-009#2`)
- [x] T010 Describe inputs, limits and the renewal of old reviews in README.md, CONTRIBUTING.md and assets/skills/

## Phase 5: Paths out of the project (issue 168)

- [x] T011 [US2] Test each field of the manifests in tests/review_inputs.rs, and attack a review in tests/invariants/evidence.rs (`req:review-inputs/fr-009#2`, `req:invariants/fr-002#3`)
- [x] T012 [US2] Keep the paths of manifests inside in src/inputs/javascript/resolve.rs, src/inputs/rust.rs and src/inputs/files.rs (`req:review-inputs/fr-009#2`)

## Phase 6: Items of Rust modules (issue 244)

- [x] T013 [US1] Test items, macros, globs and older reviews in tests/review_inputs.rs (`req:review-inputs/fr-004#2`)
- [x] T014 [US1] Follow items of other modules in src/inputs/rust/ (`req:review-inputs/fr-004#2`)
- [x] T015 [US1] Compare reviews of whole files in src/scenarios/snapshot.rs (`req:review-inputs/fr-004#2`)
- [x] T016 Describe what counts in docs/verification/scenarios.md

## Dependencies & Execution Order

Phases run in order.
