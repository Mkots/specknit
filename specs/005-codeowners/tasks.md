# Tasks: Code Owners in Reports

**Input**: Design documents from `/specs/005-codeowners/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - Know whom to contact (P1)

**Goal**: Each finding in a report has its owners.

### Tests

- [x] T001 [US1] Test the search for the file in tests/codeowners.rs (`req:codeowners/fr-002#1`)
- [x] T002 [US1] Test subdirectories and nested projects in tests/codeowners.rs (`req:codeowners/fr-003#1`)
- [x] T003 [US1] Test GitHub patterns and precedence in tests/codeowners.rs (`req:codeowners/fr-004#1`)
- [x] T004 [US1] Test GitLab patterns, sections and exclusions in tests/codeowners.rs (`req:codeowners/fr-005#1`)
- [x] T005 [US1] Test the reports of the three commands in tests/codeowners.rs (`req:codeowners/fr-007#1`)
- [x] T006 [US1] Test that nothing else changes in tests/codeowners.rs (`req:codeowners/fr-008#1`)

### Implementation

- [x] T007 [US1] Find the file in src/codeowners.rs (`req:codeowners/fr-002#1`)
- [x] T008 [US1] Find the root of the repository in src/project.rs (`req:codeowners/fr-003#1`)
- [x] T009 [US1] Parse and match GitHub rules in src/codeowners.rs (`req:codeowners/fr-004#1`)
- [x] T010 [US1] Parse and match GitLab rules in src/codeowners.rs (`req:codeowners/fr-005#1`)
- [x] T011 [US1] Attach owners to findings and show them in assets/reports/ (`req:codeowners/fr-007#1`)
- [x] T012 [US1] Leave out the fields without a lookup in src/lint.rs and src/verify.rs (`req:codeowners/fr-008#1`)

## Phase 2: User Story 2 - One project, two platforms (P2)

**Goal**: A profile selects the platform.

- [x] T013 [US2] Test the settings and their mistakes in tests/codeowners.rs (`req:codeowners/fr-001#1`)
- [x] T014 [US2] Add the settings in src/config.rs and show them in src/check.rs (`req:codeowners/fr-001#1`)

## Phase 3: User Story 3 - Notice a broken file (P2)

**Goal**: Ignored lines are named.

- [x] T015 [US3] Test missing files and malformed rules in tests/codeowners.rs (`req:codeowners/fr-006#1`)
- [x] T016 [US3] Collect the problems in src/codeowners.rs and print them in src/cli.rs (`req:codeowners/fr-006#1`)

## Phase 4: Polish

- [x] T017 Describe the settings in README.md and SECURITY.md
- [x] T018 Run the tests, `specknit lint`, `specknit trace` and `specknit verify` until all four pass

## Dependencies & Execution Order

Phases run in order. Within a story, the tests come before the implementation.
