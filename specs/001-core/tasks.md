# Tasks: Core

**Input**: Design documents from `/specs/001-core/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

The code of most requirements existed before this spec. For those, a task means: compare the code or test with the
requirement, then tag it. Tasks that change behaviour say so.

## Phase 1: Setup

- [x] T001 Run `specknit init` in this repository and fill in .specify/memory/constitution.md
- [x] T002 Check that fixtures and embedded files add no items to the trace of this repository (.ignore, assets/)

## Phase 2: Foundational

Nothing blocks the user stories: the code they need exists.

## Phase 3: User Story 1 - Trust the trace (P1)

**Goal**: `specknit lint` and `specknit trace` overlook nothing.

### Tests

- [x] T003 [US1] Check and tag the test of FR-001 (same verdict as flashtrace) in tests/conformance.rs (`req:core/fr-001#1`)
- [x] T004 [US1] Check and tag the test of FR-002 (whole project from any subdirectory) in tests/conformance.rs (`req:core/fr-002#1`)
- [x] T005 [US1] Check and tag the test of FR-003 (view of one feature) in tests/trace_feature.rs (`req:core/fr-003#1`)
- [x] T006 [US1] Check and tag the test of FR-004 (broken IDs) in tests/lint.rs (`req:core/fr-004#1`)
- [x] T007 [US1] Check and tag the test of FR-005 (broken keyword lines) in tests/lint.rs (`req:core/fr-005#1`)
- [x] T008 [US1] Check and tag the test of FR-006 (broken forwardings) in tests/lint.rs (`req:core/fr-006#1`)
- [x] T009 [US1] Check and tag the test of FR-007 (requirements without an ID) in tests/lint.rs (`req:core/fr-007#1`)
- [x] T010 [US1] Write a_design_item_without_needs in tests/lint.rs and see it fail (`req:core/fr-008#1`)
- [x] T011 [US1] Check and tag the test of FR-009 (sample IDs) in tests/lint.rs (`req:core/fr-009#1`)
- [x] T012 [US1] Check and tag the test of FR-010 (IDs of another feature) in tests/lint.rs (`req:core/fr-010#1`)
- [x] T013 [US1] Check and tag the test of FR-011 (group collisions) in tests/lint.rs (`req:core/fr-011#1`)
- [x] T014 [US1] Check and tag the workflow test in tests/workflow.rs (`req:core/sc-001#1`)

### Implementation

- [x] T015 [US1] Check and tag FR-001 in src/trace.rs (`req:core/fr-001#1`)
- [x] T016 [US1] Check and tag FR-002 in src/project.rs (`req:core/fr-002#1`)
- [x] T017 [US1] Check and tag FR-003 in src/trace.rs (`req:core/fr-003#1`)
- [x] T018 [US1] Check and tag FR-004 in src/lint.rs (`req:core/fr-004#1`)
- [x] T019 [US1] Check and tag FR-005 in src/lint.rs (`req:core/fr-005#1`)
- [x] T020 [US1] Check and tag FR-006 in src/lint.rs (`req:core/fr-006#1`)
- [x] T021 [US1] Check and tag FR-007 in src/lint.rs (`req:core/fr-007#1`)
- [x] T022 [US1] Report design items without needs, not only requirements, in src/lint.rs (`req:core/fr-008#1`)
- [x] T023 [US1] Check and tag FR-009 in src/lint.rs (`req:core/fr-009#1`)
- [x] T024 [US1] Check and tag FR-010 in src/lint.rs (`req:core/fr-010#1`)
- [x] T025 [US1] Check and tag FR-011 in src/lint.rs (`req:core/fr-011#1`)

## Phase 4: User Story 2 - Set up a project (P1)

**Goal**: One command sets up and updates a project without losing edits.

### Tests

- [x] T026 [US2] Check and tag the test of FR-012 (scaffold a project) in tests/init.rs (`req:core/fr-012#1`)
- [x] T027 [US2] Check and tag the test of FR-013 (keep edited files) in tests/init.rs (`req:core/fr-013#1`)
- [x] T028 [US2] Check and tag the test of FR-014 (protect the constitution) in tests/init.rs (`req:core/fr-014#1`)
- [x] T029 [US2] Write git_does_not_see_the_lock_file in tests/init.rs and see it fail (`req:core/fr-015#1`)
- [x] T030 [US2] Check and tag the test of FR-016 (project health) in tests/init.rs (`req:core/fr-016#1`)

### Implementation

- [x] T031 [US2] Check and tag FR-012 in src/init.rs (`req:core/fr-012#1`)
- [x] T032 [US2] Check and tag FR-013 in src/init.rs (`req:core/fr-013#1`)
- [x] T033 [US2] Check and tag FR-014 in src/init.rs (`req:core/fr-014#1`)
- [x] T034 [US2] Install .specify/.gitignore for the lock file in src/init.rs (`req:core/fr-015#1`)
- [x] T035 [US2] Check and tag FR-016 in src/check.rs (`req:core/fr-016#1`)

## Phase 5: User Story 3 - Take a feature from idea to tasks (P2)

**Goal**: Numbering, naming and next steps come from the tool.

### Tests

- [x] T036 [US3] Check and tag the test of FR-017 (create a feature) in tests/feature.rs (`req:core/fr-017#1`)
- [x] T037 [US3] Check and tag the test of FR-018 (unique ID group) in tests/feature.rs (`req:core/fr-018#1`)
- [x] T038 [US3] Check and tag the test of FR-019 (descriptions in Cyrillic) in tests/feature.rs (`req:core/fr-019#1`)
- [x] T039 [US3] Check and tag the test of FR-020 (parallel creation) in tests/feature.rs (`req:core/fr-020#1`)
- [x] T040 [US3] Check and tag the test of FR-021 (create plan and tasks) in tests/feature.rs (`req:core/fr-021#1`)
- [x] T041 [US3] Extend the_next_step_follows_the_documents in tests/feature.rs with quoted markers and see it fail (`req:core/fr-022#1`)
- [x] T042 [US3] Check and tag the test of FR-023 (stay inside specs) in tests/feature.rs (`req:core/fr-023#1`)
- [x] T043 [US3] Check and tag the test of FR-024 (project templates) in tests/feature.rs (`req:core/fr-024#1`)

### Implementation

- [x] T044 [US3] Check and tag FR-017 in src/feature.rs (`req:core/fr-017#1`)
- [x] T045 [US3] Check and tag FR-018 in src/feature.rs (`req:core/fr-018#1`)
- [x] T046 [US3] Check and tag FR-019 in src/feature.rs (`req:core/fr-019#1`)
- [x] T047 [US3] Check and tag FR-020 in src/feature.rs (`req:core/fr-020#1`)
- [x] T048 [US3] Check and tag FR-021 in src/feature.rs (`req:core/fr-021#1`)
- [x] T049 [US3] Ignore clarification markers in code and comments in src/feature.rs (`req:core/fr-022#1`)
- [x] T050 [US3] Check and tag FR-023 in src/feature.rs (`req:core/fr-023#1`)
- [x] T051 [US3] Check and tag FR-024 in src/templates.rs (`req:core/fr-024#1`)

## Phase 6: User Story 4 - Let an agent do the work (P2)

**Goal**: Skills can rely on output and exit codes.

### Tests

- [x] T052 [US4] Check and tag the test of FR-025 (skill for each step) in tests/skills.rs (`req:core/fr-025#1`)
- [x] T053 [US4] Write every_command_except_init_prints_json in tests/cli.rs (`req:core/fr-026#1`)
- [x] T054 [US4] Write exit_codes_tell_clean_defects_and_failure_apart in tests/cli.rs (`req:core/fr-027#1`)

### Implementation

- [x] T055 [US4] Check and tag FR-025 in src/skills.rs (`req:core/fr-025#1`)
- [x] T056 [US4] Check and tag FR-026 in src/output.rs (`req:core/fr-026#1`)
- [x] T057 [US4] Check and tag FR-027 in src/error.rs (`req:core/fr-027#1`)

## Phase 7: Polish

- [x] T058 Run `specknit lint`, `specknit trace` and the official `flashtrace` on this repository in .github/workflows/ci.yml, and check that the installed files are current
- [x] T059 Describe the dogfooding setup in README.md
- [x] T060 Run `cargo test`, `specknit lint` and `specknit trace` until all three pass

## Dependencies & Execution Order

Phase 1 comes first. The user stories do not depend on each other. Within a story, the tests come before the
implementation. Phase 7 comes last. The smallest useful delivery is user story 1.

## Phase 8: Convergence

- [x] T061 Check Ukrainian letters, which the test of FR-019 left out, in tests/feature.rs per FR-019 (`req:core/fr-019#1`) (partial)
- [x] T062 Check `Covers:` and `Tags:` lines, which the test of FR-005 left out, in tests/lint.rs per FR-005 (`req:core/fr-005#1`) (partial)

## Phase 9: Safe writes and releases (issue 13)

### Tests

- [x] T063 [US2] Test links that lead out of the project in tests/files.rs (`req:core/fr-028#1`)
- [x] T064 [US2] Test writes that fail, permissions and replaced files in tests/files.rs (`req:core/fr-029#1`)
- [x] T065 [US3] Test malformed input in tests/files.rs (`req:core/fr-030#1`)
- [x] T066 [US4] Test that each skill states what it trusts in tests/skills.rs (`req:core/fr-031#1`)

### Implementation

- [x] T067 [US2] Resolve links before a write in src/files.rs, and use it in src/init.rs and src/feature.rs (`req:core/fr-028#1`)
- [x] T068 [US2] Move finished files into place in src/files.rs (`req:core/fr-029#1`)
- [x] T069 [US3] Refuse an unusable `SPECIFY_FEATURE_DIRECTORY` and explain a malformed feature.json in src/feature.rs (`req:core/fr-030#1`)
- [x] T070 [US4] Add the trust section to the skills in assets/skills/ (`req:core/fr-031#1`)
- [x] T071 Describe the trust model in SECURITY.md, and the checks and the release in CONTRIBUTING.md
- [x] T072 Run the tests, `specknit lint`, `specknit trace` and `specknit verify` until all four pass

## Phase 10: Output that cannot be written (issue 28)

### Tests

- [x] T073 [US4] Test a full device and a closed pipe in tests/cli.rs (`req:core/fr-032#1`)

### Implementation

- [x] T074 [US4] Report a failed write to stdout in src/output.rs (`req:core/fr-032#1`)

## Phase 11: Writes of all commands (issue 166)

### Tests

- [x] T075 [US2] Test links that lead out of the project for `fingerprint` and the other commands that write, in tests/files.rs (`req:core/fr-028#2`)

### Implementation

- [x] T076 [US2] Write and remove through src/files.rs in src/verify/fingerprint.rs and src/auto/record.rs (`req:core/fr-028#2`)
- [x] T077 [US2] Forbid direct writes outside of src/files.rs in clippy.toml, and explain each exception (`req:core/fr-028#2`)
- [x] T078 Update SECURITY.md, CONTRIBUTING.md and docs/migrations/0.5.md
- [x] T079 Run the tests and `mise run dogfood` until both pass
