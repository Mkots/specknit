# Tasks: Runners

**Input**: Design documents from `/specs/006-runners/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Setup

- [x] T001 Add `tree-sitter` and `tree-sitter-typescript` to Cargo.toml
- [x] T002 Create projects with reports of real runs in tests/fixtures/runners/

## Phase 2: Foundational

- [x] T003 Define the interface and the registry in src/runners/mod.rs (`req:runners/fr-010#1`)
- [x] T004 Move the Rust adapter behind it in src/runners/nextest.rs
- [x] T005 Write the conformance helper in tests/common/adapter.rs

## Phase 3: User Story 1 - Verify TypeScript and JavaScript tests (P1)

**Goal**: A tag at a Vitest or Playwright test is checked against a report.

### Tests

- [x] T006 [US1] Test `--runner`, `--results` and `--root` in tests/runners.rs (`req:runners/fr-001#2`)
- [x] T007 [US1] Test each outcome of Vitest in tests/runners.rs (`req:runners/fr-003#1`)
- [x] T008 [US1] Test each outcome of Playwright in two projects in tests/runners.rs (`req:runners/fr-004#1`)
- [x] T009 [US1] Test nested suites and escapes in tests/runners.rs (`req:runners/fr-005#1`)
- [x] T010 [US1] Test generated and repeated titles in tests/runners.rs (`req:runners/fr-006#1`)
- [x] T011 [US1] Test a report of another place in tests/runners.rs (`req:runners/fr-009#1`)

### Implementation

- [x] T012 [US1] Add the options in src/cli.rs (`req:runners/fr-001#2`)
- [x] T013 [US1] Read Vitest's report in src/runners/vitest.rs (`req:runners/fr-003#1`)
- [x] T014 [US1] Read Playwright's report in src/runners/playwright.rs (`req:runners/fr-004#1`)
- [x] T015 [US1] Find the test behind a tag in src/runners/js_tests.rs (`req:runners/fr-005#1`)
- [x] T016 [US1] Refuse titles that only a run knows in src/runners/js_tests.rs (`req:runners/fr-006#1`)
- [x] T017 [US1] Refuse a report of another place in src/runners/js_tests.rs (`req:runners/fr-009#1`)

## Phase 4: User Story 2 - One repository, several runners (P1)

**Goal**: One command checks all reports of a monorepo.

### Tests

- [x] T018 [US2] Test the list, profiles and mistakes in tests/runners.rs (`req:runners/fr-002#1`)
- [x] T019 [US2] Test equal names in two packages in tests/runners.rs (`req:runners/fr-007#1`)
- [x] T020 [US2] Test an old report and one without a start in tests/runners.rs (`req:runners/fr-008#2`)

### Implementation

- [x] T021 [US2] Add `verify.reports` in src/config.rs (`req:runners/fr-002#1`)
- [x] T022 [US2] Choose the reports for a tag in src/verify.rs (`req:runners/fr-007#1`)
- [x] T023 [US2] Check the age of every report in src/verify.rs (`req:runners/fr-008#2`)

## Phase 5: User Story 3 - Add another runner (P2)

**Goal**: A runner is added with an adapter and an entry.

### Tests

- [x] T024 [US3] Test the contract, also of an adapter for tests, in tests/runners.rs (`req:runners/fr-010#1`)

### Implementation

- [x] T025 [US3] Pass the registry through src/cli.rs (`req:runners/fr-010#1`)

## Phase 6: Polish

- [x] T026 Describe reports, configuration and CI in README.md, the adapters in CONTRIBUTING.md, the trust in SECURITY.md
- [x] T027 Run the tests, `specknit lint`, `specknit trace` and `specknit verify` until all four pass

## Phase 7: Options keep the settings (issue 163)

- [x] T028 [US2] Test the options with `projects`, `shards`, `coverage`, `source` and the matrix in tests/runners.rs (`req:runners/fr-001#2`)
- [x] T029 [US2] Choose the configured report in src/cli/overrides.rs (`req:runners/fr-001#2`)
- [x] T030 Describe it in docs/reference/, docs/verification/test-results.md and docs/migrations/0.5.md

## Phase 8: One run of a workspace (issue 167)

- [x] T031 [US2] Test parts, other workspaces and other formats in tests/runners.rs (`req:runners/fr-011#1`)
- [x] T032 [US2] Compare the runs in src/verify/reports.rs (`req:runners/fr-011#1`)
- [x] T033 Describe several jobs in docs/verification/rust.md and docs/migrations/0.5.md

## Dependencies & Execution Order

Phases run in order. Within a story, the tests come before the implementation.
