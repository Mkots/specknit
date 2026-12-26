# Tasks: Invariants that hold for every command

**Input**: Design documents from `/specs/054-invariants/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundation

- [x] T001 Move the workspace of tests/affected.rs to tests/common/workspace.rs, with packages of any number and links
- [x] T002 Add proptest in Cargo.toml and .specify/memory/stack.md

## Phase 2: User Story 1 - A green result means what it says (P1)

- [x] T003 [US1] Attack the order of files and repeated runs in tests/invariants/determinism.rs (`req:invariants/fr-001#1`)
- [x] T004 [US1] Name files of the base without the temporary directory in src/git.rs (`req:invariants/fr-001#1`)
- [x] T005 [US1] Attack reports, helpers and projects in tests/invariants/evidence.rs (`req:invariants/fr-002#3`)
- [x] T006 [US1] Damage every input in tests/invariants/degradation.rs (`req:invariants/fr-003#2`)
- [x] T007 [US1] Weaken the policy of approvals in tests/invariants/policy.rs (`req:invariants/fr-005#2`)
- [x] T008 [US1] Look for results without a reason in tests/invariants/explainability.rs (`req:invariants/fr-006#1`)
- [x] T009 [US1] Compare with a checkout elsewhere in tests/invariants/reproducibility.rs (`req:invariants/fr-007#1`)
- [x] T010 [US1] Record the fields of the formats in tests/invariants/compatibility.rs (`req:invariants/fr-008#1`)
- [x] T011 [US1] Compare two runners in .github/workflows/ci.yml with scripts/ci/same-evaluation.sh

## Phase 3: User Story 2 - The fast result agrees with the full one (P1)

- [x] T012 [US2] Generate workspaces, references and changes in tests/invariants/incremental.rs (`req:invariants/fr-004#1`)

## Phase 4: Polish

- [x] T013 Describe the suite in CONTRIBUTING.md

## Phase 5: Known gaps

- [x] T014 [P] Attack a preserved modification time in tests/invariants/evidence.rs, after issue 98 (`req:invariants/fr-002#3`)
- [x] T015 [P] Attack shards of different commits in tests/invariants/evidence.rs, after issue 99 (`req:invariants/fr-002#3`)
- [x] T016 [P] Attack a requirement with a new text at the same revision in tests/invariants/evidence.rs, after issue 101 (`req:invariants/fr-002#3`)
- [x] T017 [P] Attack Markdown that is loaded at run time in tests/invariants/incremental.rs, after issue 104 (`req:invariants/fr-004#1`)
- [x] T018 [P] Attack weaker settings, a removed scenario and a removed source in tests/invariants/policy.rs, after issue 105 (`req:invariants/fr-005#2`)
- [x] T019 [P] Attack a missing project that no scenario names in tests/invariants/evidence.rs, after issue 114 (`req:invariants/fr-002#3`)
- [x] T020 [P] Attack the gate with a deleted feature in tests/invariants/degradation.rs, after issue 164 (`req:invariants/fr-003#2`)

## Dependencies & Execution Order

Phases run in order.
