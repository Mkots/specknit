# Tasks: Project Configuration

**Input**: Design documents from `/specs/004-config/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Setup

- [x] T001 Add `toml` to Cargo.toml

## Phase 2: User Story 1 - Stricter in CI than at home (P1)

**Goal**: The same project has a different lint outcome in each profile.

### Tests

- [x] T002 [US1] Test subdirectories with and without `.specify/` in tests/config.rs (`req:config/fr-001#1`)
- [x] T003 [US1] Test the selection of the profile in tests/config.rs (`req:config/fr-002#1`)
- [x] T004 [US1] Test inheritance and overrides in tests/config.rs (`req:config/fr-003#1`)
- [x] T005 [US1] Test the threshold in every form of the report in tests/config.rs (`req:config/fr-004#1`)
- [x] T006 [US1] Test reporting of the three commands in tests/config.rs (`req:config/fr-005#1`)

### Implementation

- [x] T007 [US1] Find the root in src/project.rs (`req:config/fr-001#1`)
- [x] T008 [US1] Add the profiles in src/config.rs and `--profile` in src/cli.rs (`req:config/fr-002#1`)
- [x] T009 [US1] Resolve the settings in src/config.rs (`req:config/fr-003#1`)
- [x] T010 [US1] Apply the threshold in src/lint.rs (`req:config/fr-004#1`)
- [x] T011 [US1] Apply the setting and add `--no-github-actions` in src/cli.rs (`req:config/fr-005#1`)
- [x] T012 [US1] Allow the setting in specs/003-reports/spec.md and check its code and test (`req:reports/fr-007#2`)

## Phase 3: User Story 2 - Trust the configuration (P2)

**Goal**: Mistakes are named, and the effective settings are visible.

- [x] T013 [US2] Test broken files in tests/config.rs (`req:config/fr-006#1`)
- [x] T014 [US2] Test the output of `check` in tests/config.rs (`req:config/fr-007#1`)
- [x] T015 [US2] Report file and place in src/config.rs (`req:config/fr-006#1`)
- [x] T016 [US2] Show the settings in src/check.rs (`req:config/fr-007#1`)

## Phase 4: Polish

- [x] T017 Add specknit.toml for specknit itself and use the CI profile in .github/workflows/ci.yml
- [x] T018 Describe the configuration in README.md and SECURITY.md
- [x] T019 Run the tests, `specknit lint`, `specknit trace` and `specknit verify` until all four pass

## Phase 5: Kinds of files (issue 104)

- [x] T100 Test the table `[impact]` in tests/config.rs (`req:config/fr-008#1`)
- [x] T101 Read it in src/config/file.rs, and show it in src/check.rs (`req:config/fr-008#1`)

## Dependencies & Execution Order

Phases run in order. Within a story, the tests come before the implementation.
