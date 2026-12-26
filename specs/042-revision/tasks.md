# Tasks: Changed requirements need a revision

**Input**: Design documents from `/specs/042-revision/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - No silent change of a promise (P1)

- [x] T001 [US1] Test the check, the gate and the new revision in tests/revision.rs (`req:revision/fr-001#2`, `req:revision/fr-002#1`, `req:revision/fr-003#1`, `req:revision/fr-004#1`)
- [x] T002 [US1] Find and show the texts in src/revision/mod.rs and src/revision/report.rs (`req:revision/fr-001#2`, `req:revision/fr-002#1`)
- [x] T003 [US1] Add the rule in src/policy/mod.rs, src/config/policy.rs and src/gate/mod.rs (`req:revision/fr-003#1`, `req:policy/fr-001#2`)
- [x] T004 [US1] Raise a revision in src/revision/bump.rs (`req:revision/fr-004#1`)

## Phase 2: User Story 2 - Repair a typo without noise (P1)

- [x] T005 [US2] Test confirmations in tests/revision.rs (`req:revision/fr-005#1`, `req:revision/fr-006#1`)
- [x] T006 [US2] Ask and record in src/revision/confirm.rs and src/revision/record.rs (`req:revision/fr-005#1`, `req:revision/fr-006#1`)

## Phase 3: Polish

- [x] T007 Use the rule in specknit.toml and scripts/tasks/dogfood.sh, and describe it in docs/guides/revisions.md and the skills

## Phase 4: The first link (issue 170)

- [x] T100 Test a changed text that gets its first code in tests/revision.rs (`req:revision/fr-001#2`)
- [x] T101 Look at the links of both sides in src/revision/mod.rs, and describe it in docs/ (`req:revision/fr-001#2`)

## Dependencies & Execution Order

Phases run in order.
