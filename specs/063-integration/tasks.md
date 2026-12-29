# Tasks: Integration with an attested verdict

**Input**: Design documents from `/specs/063-integration/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundational

- [x] T001 Add verifiers and levels to `[coordination]` in src/config/file.rs and src/config/mod.rs (`req:integration/fr-001#1`, `req:integration/fr-002#1`)
- [x] T002 Show weaker ones in src/policy_diff/settings.rs (`req:integration/fr-003#1`)
- [x] T003 Test both in tests/integration.rs (`req:integration/fr-001#1`, `req:integration/fr-002#1`, `req:integration/fr-003#1`)

## Phase 2: User Story 2 - Bring checked work to the main branch in one step (P1)

- [x] T004 [US2] Add the entries for submitted, withdrawn and finished work in src/ledger/finish.rs, src/ledger/mod.rs, src/ledger/state.rs and src/ledger/rules.rs (`req:integration/fr-004#1`, `req:integration/fr-005#1`, `req:integration/fr-009#2`)
- [x] T005 [US2] Push several branches in one step in src/remote/push.rs, and read the history in src/remote/history.rs (`req:integration/fr-005#1`)
- [x] T006 [US2] Judge entries with the settings of their base in src/claim/reading.rs and src/claim/base.rs (`req:integration/fr-006#1`)
- [x] T007 [US2] Submit and finish work in src/claim/finish.rs, src/claim/check.rs and src/claim/mod.rs (`req:integration/fr-004#1`, `req:integration/fr-005#1`, `req:integration/fr-006#1`)
- [x] T008 [US2] Take finished tasks as done in src/task_graph/mod.rs, src/claim/mod.rs and src/cli/mod.rs (`req:integration/fr-009#2`)
- [x] T009 [US2] Test levels, races and four clones in tests/claim_finish.rs (`req:integration/fr-004#1`, `req:integration/fr-005#1`, `req:integration/fr-006#1`, `req:integration/fr-009#2`)

## Phase 3: User Story 3 - Know that nothing goes around it (P2)

- [x] T010 [US3] Refuse pushes in src/claim/hook.rs (`req:integration/fr-010#1`)
- [x] T011 [US3] Try the remote in src/claim/doctor.rs, and compare it with the ledger in src/claim/audit.rs (`req:integration/fr-007#1`, `req:integration/fr-008#1`)
- [x] T012 [US3] Test forged entries, races and the maintenance of Git in tests/claim_hook.rs, and the rest in tests/claim_finish.rs (`req:integration/fr-007#1`, `req:integration/fr-008#1`, `req:integration/fr-010#1`)

## Phase 4: Polish

- [x] T013 Write docs/guides/integration.md, and update docs/guides/claims.md, docs/reference/commands.md, docs/migrations/0.9.md and SECURITY.md

## Dependencies & Execution Order

Tasks run in order.
