# Tasks: Verify

**Input**: Design documents from `/specs/002-verify/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Setup

- [x] T001 Add `syn`, `proc-macro2` and `roxmltree` to Cargo.toml, and a JUnit path to .config/nextest.toml

## Phase 2: Foundational

- [x] T002 Hand out test tags, traced files and the number of defects in src/trace.rs
- [x] T003 Read nextest's JUnit report in src/junit.rs

## Phase 3: User Story 1 - Know that the tagged tests pass (P1)

**Goal**: `specknit verify` is clean only when each requirement has a test that passed.

### Tests

- [x] T004 [US1] Test failed, skipped and missing results in tests/verify.rs (`req:verify/fr-001#1`)
- [x] T005 [US1] Test a project with trace defects in tests/verify.rs (`req:verify/fr-002#1`)
- [x] T006 [US1] Test equal names in different binaries and modules in tests/verify.rs (`req:verify/fr-003#1`)
- [x] T007 [US1] Test tags without a test in tests/verify.rs (`req:verify/fr-005#1`)
- [x] T008 [US1] Test results older than the code in tests/verify.rs (`req:verify/fr-006#2`)
- [x] T009 [US1] Test a flaky test in tests/verify.rs (`req:verify/fr-007#2`)
- [x] T010 [US1] Test missing and damaged reports in tests/verify.rs (`req:verify/fr-008#1`)

### Implementation

- [x] T011 [US1] Combine tags and results in src/verify.rs (`req:verify/fr-001#1`)
- [x] T012 [US1] Add the defects of the trace in src/verify.rs (`req:verify/fr-002#1`)
- [x] T013 [US1] Find the test behind a tag in src/rust_tests.rs (`req:verify/fr-003#1`)
- [x] T014 [US1] Explain tags without a test in src/rust_tests.rs (`req:verify/fr-005#1`)
- [x] T015 [US1] Compare the age of report and sources in src/verify.rs (`req:verify/fr-006#2`)
- [x] T016 [US1] Tell flaky from passed in src/junit.rs (`req:verify/fr-007#2`)
- [x] T017 [US1] Explain unusable reports in src/junit.rs (`req:verify/fr-008#1`)
- [x] T018 [US1] Add the command in src/cli.rs

## Phase 4: User Story 2 - Several tests for one requirement (P2)

**Goal**: A tagged module stands for all its tests.

### Tests

- [x] T019 [US2] Test inline modules and modules in other files in tests/verify.rs (`req:verify/fr-004#1`)

### Implementation

- [x] T020 [US2] List the tests of a module in src/rust_tests.rs (`req:verify/fr-004#1`)

## Phase 5: Polish

- [x] T021 Run the tests with nextest and `specknit verify` in .github/workflows/ci.yml
- [x] T022 Describe `specknit verify` in README.md
- [x] T023 Run the tests, `specknit lint`, `specknit trace` and `specknit verify` until all four pass

## Phase 6: Unknown age (issue 28)

### Tests

- [x] T024 [US1] Test missing and unavailable files in tests/verify.rs (`req:verify/fr-009#2`)

### Implementation

- [x] T025 [US1] Refuse a verdict when an age is unknown in src/verify/freshness.rs (`req:verify/fr-009#2`)

## Phase 7: Flaky tests (issue 103)

- [x] T026 [US1] Test the policies in tests/retries.rs (`req:verify/fr-010#1`, `req:verify/fr-011#1`, `req:verify/fr-012#1`, `req:verify/fr-013#1`, `req:verify/fr-014#1`)
- [x] T027 [US1] Read the policy in src/config/, and count and judge in src/verify/retries.rs (`req:verify/fr-010#1`, `req:verify/fr-011#1`, `req:verify/fr-012#1`, `req:verify/fr-013#1`)
- [x] T028 [US1] Count the tests in src/verify/report.rs and src/gate/report.rs (`req:verify/fr-014#1`)

## Phase 8: What a test relies on (issue 165)

- [x] T029 [US1] Compare all commands for each kind of input in tests/relying.rs (`req:verify/fr-015#1`, `req:verify/fr-016#1`)
- [x] T030 [US1] Decide in one place, src/verify/relying.rs, for src/verify/mod.rs and src/verify/inspection.rs (`req:verify/fr-015#1`, `req:gate/fr-010#1`)
- [x] T031 [US1] Name what is unknown in src/verify/report.rs (`req:verify/fr-016#1`)
- [x] T032 Describe it in docs/verification/test-results.md and docs/migrations/0.5.md

## Phase 9: Results that Git tracks (issue 162)

- [x] T033 [US1] Test reports in Git, behind a link and without a repository in tests/verify.rs (`req:verify/fr-017#1`)
- [x] T034 [US1] Refuse them in src/verify/freshness.rs with src/git.rs (`req:verify/fr-017#1`)

## Dependencies & Execution Order

Phases run in order. Within a story, the tests come before the implementation.
