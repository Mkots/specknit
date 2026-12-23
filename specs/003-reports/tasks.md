# Tasks: Reports

**Input**: Design documents from `/specs/003-reports/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Setup

- [x] T001 Add `minijinja` to Cargo.toml
- [x] T002 Let `Sandbox` set environment variables in tests/common/mod.rs

## Phase 2: Foundational

- [x] T003 Return the report of the trace after printing it in src/trace.rs
- [x] T004 Add the two options to `lint`, `trace` and `verify` in src/cli.rs

## Phase 3: User Story 1 - See on the run page what failed (P1)

**Goal**: The run page names what needs attention.

### Tests

- [x] T005 [US1] Test the section of each command in tests/reports.rs (`req:reports/fr-001#1`)
- [x] T006 [US1] Test a report with many findings in tests/reports.rs (`req:reports/fr-002#1`)
- [x] T007 [US1] Test values that contain Markdown in tests/reports.rs (`req:reports/fr-003#1`)
- [x] T008 [US1] Test commands that cannot run in tests/reports.rs (`req:reports/fr-005#1`)
- [x] T009 [US1] Test unwritable destinations in tests/reports.rs (`req:reports/fr-006#1`)
- [x] T010 [US1] Test the output stream and unset variables in tests/reports.rs (`req:reports/fr-007#2`)

### Implementation

- [x] T011 [US1] Write the section in src/publish.rs (`req:reports/fr-001#1`)
- [x] T012 [US1] Limit entries and values in src/publish.rs (`req:reports/fr-002#1`)
- [x] T013 [US1] Escape Markdown in src/publish.rs (`req:reports/fr-003#1`)
- [x] T014 [US1] Record errors in src/publish.rs (`req:reports/fr-005#1`)
- [x] T015 [US1] Collect failed destinations in src/publish.rs (`req:reports/fr-006#1`)
- [x] T016 [US1] Find the destinations in src/publish.rs (`req:reports/fr-007#2`)

## Phase 4: User Story 2 - Let later steps react (P2)

**Goal**: A step has the outputs `ok` and `outcome`.

- [x] T017 [US2] Test outputs and existing content in tests/reports.rs (`req:reports/fr-004#1`)
- [x] T018 [US2] Append the outputs in src/publish.rs (`req:reports/fr-004#1`)

## Phase 5: User Story 3 - Read the full report in a browser (P2)

**Goal**: One HTML file has the complete report.

### Tests

- [x] T019 [US3] Test the layout and the details of each report in tests/reports.rs (`req:reports/fr-008#1`)
- [x] T020 [US3] Test values that contain HTML in tests/reports.rs (`req:reports/fr-009#1`)
- [x] T021 [US3] Test a report inside the project in tests/reports.rs (`req:reports/fr-010#1`)

### Implementation

- [x] T022 [US3] Add the templates in assets/reports/ and render them in src/publish.rs (`req:reports/fr-008#1`)
- [x] T023 [US3] Escape values in src/publish.rs (`req:reports/fr-009#1`)
- [x] T024 [US3] Leave reports out of the age check in src/verify.rs (`req:reports/fr-010#1`)

## Phase 6: Polish

- [x] T025 Publish the summaries in .github/workflows/ci.yml
- [x] T026 Describe the options and the outputs in README.md
- [x] T027 Run the tests, `specknit lint`, `specknit trace` and `specknit verify` until all four pass

## Dependencies & Execution Order

Phases run in order. Within a story, the tests come before the implementation.
