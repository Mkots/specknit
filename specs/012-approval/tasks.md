# Tasks: Approval of specifications with Minisign

**Input**: Design documents from `/specs/012-approval/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundational

- [x] T001 Add `minisign` and `rpassword` to Cargo.toml
- [x] T002 Read and validate the policy in src/approval/policy.rs and src/config/ (`req:approval/fr-002#1`)

## Phase 2: User Story 1 - Nothing changes without protection (P1)

- [x] T003 [US1] Test projects without protection in tests/approval.rs (`req:approval/fr-001#1`)
- [x] T004 [US1] Leave approvals out of all output in src/approval/mod.rs (`req:approval/fr-001#1`)

## Phase 3: User Story 2 - A reviewer approves a spec (P1)

- [x] T005 [US2] Test signing, tampering, reuse and links in tests/approval.rs (`req:approval/fr-003#1`, `req:approval/fr-004#1`, `req:approval/fr-005#1`, `req:approval/fr-006#1`)
- [x] T006 [US2] Find the protected files in src/approval/scan.rs (`req:approval/fr-006#1`)
- [x] T007 [US2] Make and check signatures in src/approval/signature.rs (`req:approval/fr-004#1`, `req:approval/fr-005#1`)
- [x] T008 [US2] Add `specknit approve` in src/approval/sign.rs (`req:approval/fr-003#1`)
- [x] T009 [US2] Show the result in `check` and `verify` (`req:approval/fr-009#1`)

## Phase 4: User Story 3 - A change cannot switch the protection off (P1)

- [x] T010 [US3] Test attempts to get around the policy in tests/approval.rs (`req:approval/fr-007#1`, `req:approval/fr-008#1`)
- [x] T011 [US3] Read the trusted base in src/git.rs and compare in src/approval/mod.rs (`req:approval/fr-007#1`, `req:approval/fr-008#1`)

## Phase 5: Polish

- [x] T012 Describe setup, approval and CI in README.md, SECURITY.md and CONTRIBUTING.md
- [x] T013 Exchange signatures with the `minisign` tool

## Dependencies & Execution Order

Phases run in order.
