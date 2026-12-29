# Tasks: Signed independent review of a change

**Input**: Design documents from `/specs/064-change-review/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundational

- [x] T001 Read `agents` and `reviews` in src/config/file.rs and src/config/mod.rs, and show weaker ones in src/policy_diff/settings.rs (`req:change-review/fr-001#1`, `req:change-review/fr-002#1`)
- [x] T002 Sign and check texts in src/ssh/, next to the signatures of commits (`req:change-review/fr-004#1`)
- [x] T003 Find out what a change is and who made it in src/change_review/ (`req:change-review/fr-003#1`, `req:change-review/fr-006#1`)

## Phase 2: User Story 1 - Nobody merges a change that only its author has seen (P1)

- [x] T004 [US1] Decide which verdicts count in src/change_review/ (`req:change-review/fr-007#1`)
- [x] T005 [US1] Add `specknit review accept`, `reject` and `check` in src/cli/ (`req:change-review/fr-005#1`, `req:change-review/fr-009#1`)
- [x] T006 [US1] Demand reviews in src/gate/ (`req:change-review/fr-008#1`)
- [x] T007 [US1] Leave records out of the claims in src/claim/check.rs (`req:change-review/fr-004#1`)

## Phase 3: User Story 2 - A verdict counts only for what was looked at (P1)

- [x] T008 [US2] Test settings, verdicts, authors and the gate in tests/change_review.rs (`req:change-review/fr-001#1`, `req:change-review/fr-002#1`, `req:change-review/fr-003#1`, `req:change-review/fr-004#1`, `req:change-review/fr-005#1`, `req:change-review/fr-006#1`, `req:change-review/fr-007#1`, `req:change-review/fr-008#1`, `req:change-review/fr-009#1`)

## Phase 4: Polish

- [x] T009 Write docs/guides/review-of-a-change.md, and update docs/reference/, docs/migrations/0.9.md, docs/security/weaker-checks.md and SECURITY.md

## Dependencies & Execution Order

Phases run in order.
