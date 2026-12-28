# Tasks: Claims of tasks over plain Git

**Input**: Design documents from `/specs/059-claims/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundational

- [x] T001 Write the format, the state and the rules in src/ledger/ (`req:claims/fr-001#1`, `req:claims/fr-003#1`, `req:claims/fr-004#1`, `req:claims/fr-005#1`, `req:claims/fr-007#1`)
- [x] T002 Fetch, commit and push in src/remote/ (`req:claims/fr-002#1`, `req:claims/fr-008#1`, `req:claims/fr-010#1`)
- [x] T003 Add `[coordination]` in src/config/file.rs, and show its changes in src/policy_diff/settings.rs (`req:claims/fr-009#1`)

## Phase 2: User Story 1 - Nobody starts what somebody else does (P1)

- [x] T004 [US1] Read settings, plan and inputs of the main branch in src/claim/base.rs (`req:claims/fr-003#1`, `req:claims/fr-012#1`)
- [x] T005 [US1] Take tasks in src/claim/mod.rs (`req:claims/fr-002#1`, `req:claims/fr-004#1`)
- [x] T006 [US1] Show the claims in src/claim/report.rs (`req:claims/fr-011#1`)
- [x] T007 [US1] Test races, conflicts and limits in tests/claims.rs (`req:claims/fr-002#1`, `req:claims/fr-003#1`, `req:claims/fr-004#1`, `req:claims/fr-005#1`)

## Phase 3: User Story 2 - A claim that can be trusted after a failure (P1)

- [x] T008 [US2] Find a request again, release and take over in src/claim/mod.rs (`req:claims/fr-006#1`, `req:claims/fr-007#1`)
- [x] T009 [US2] Test lost answers and old claims in tests/claims.rs (`req:claims/fr-006#1`, `req:claims/fr-007#1`)

## Phase 4: User Story 3 - Know who it is (P2)

- [x] T010 [US3] Test signatures and settings in tests/claims.rs (`req:claims/fr-008#1`, `req:claims/fr-009#1`)

## Phase 5: Polish

- [x] T011 Measure 4, 16, 64 and 128 workers, and write docs/guides/claims.md
- [x] T012 Update SECURITY.md, docs/reference/configuration.md and docs/reference/commands.md

## Dependencies & Execution Order

Phases run in order.
