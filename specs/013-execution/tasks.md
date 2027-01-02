# Tasks: Execution evidence for Rust tests

**Input**: Design documents from `/specs/013-execution/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundational

- [x] T001 Collect coverage for each attempt in scripts/evidence/ and prove it on `refuse_outdated`
- [x] T002 Generate evidence of real runs in tests/fixtures/evidence/

## Phase 2: User Story 1 - See whether a test reached the code (P1)

- [x] T003 [US1] Test hits, misses, retries and unknown results in tests/execution.rs (`req:execution/fr-001#1`, `req:execution/fr-003#1`, `req:execution/fr-004#1`, `req:execution/fr-005#1`)
- [x] T004 [US1] Find the function behind a tag, with tests, in src/verify/execution/function.rs (`req:execution/fr-002#1`)
- [x] T005 [US1] Keep the run and the attempt of a test result in src/runners/ (`req:execution/fr-003#1`)
- [x] T006 [US1] Read the evidence in src/verify/execution/evidence.rs (`req:execution/fr-003#1`, `req:execution/fr-007#1`)
- [x] T007 [US1] Combine tests, requirements and targets in src/verify/execution/mod.rs (`req:execution/fr-004#1`)
- [x] T008 [US1] Show the pairs in src/verify/execution/report.rs and assets/reports/verify.html (`req:execution/fr-005#1`)

## Phase 3: User Story 2 - Hold a minimum in CI (P2)

- [x] T009 [US2] Test the minimum and unusable input in tests/execution.rs (`req:execution/fr-006#1`, `req:execution/fr-007#1`)
- [x] T010 [US2] Add the options and settings in src/cli/ and src/config/ (`req:execution/fr-001#1`, `req:execution/fr-006#1`)

## Phase 4: Polish

- [x] T011 Collect evidence for specknit in .github/workflows/ci.yml
- [x] T012 Describe the recipe, its cost and its limits in README.md and CONTRIBUTING.md

## Phase 5: Smaller evidence

- [x] T013 Test the list of files and the evidence reduced to it in tests/execution.rs (`req:execution/fr-008#1`)
- [x] T014 List the files of each attempt in src/verify/execution/files.rs and export no others in scripts/evidence/ (`req:execution/fr-008#1`)

## Dependencies & Execution Order

Phases run in order.
