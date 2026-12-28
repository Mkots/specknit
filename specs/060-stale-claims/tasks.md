# Tasks: Stale claims and changes outside of a claim

**Input**: Design documents from `/specs/060-stale-claims/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundational

- [x] T001 Compare the inputs of a claim in src/ledger/stale.rs, and add the entries for renewed and wider claims in src/ledger/mod.rs and src/ledger/state.rs (depends on claims/T001) (`req:stale-claims/fr-001#1`)
- [x] T002 Find the shortest way to an item in src/trace/graph.rs (`req:stale-claims/fr-002#1`)

## Phase 2: User Story 1 - Notice that the ground moved (P1)

- [x] T003 [US1] Assess a claim with ways and settings in src/claim/stale.rs and src/claim/base.rs (`req:stale-claims/fr-001#1`, `req:stale-claims/fr-002#1`, `req:stale-claims/fr-005#1`)
- [x] T004 [US1] Renew claims in src/claim/mod.rs and src/ledger/rules.rs (`req:stale-claims/fr-004#1`)
- [x] T005 [US1] Show stale claims in src/claim/report.rs and src/cli/claim.rs (`req:stale-claims/fr-003#1`)
- [x] T006 [US1] Test stale, current and renewed claims in tests/stale_claims.rs (`req:stale-claims/fr-001#1`, `req:stale-claims/fr-002#1`, `req:stale-claims/fr-003#1`, `req:stale-claims/fr-004#1`, `req:stale-claims/fr-005#1`)

## Phase 3: User Story 2 - Stay in the claim (P1)

- [x] T007 [US2] Hold a change against its claims in src/claim/check.rs (`req:stale-claims/fr-006#1`, `req:stale-claims/fr-007#1`)
- [x] T008 [US2] Add files to a claim in src/claim/mod.rs and src/ledger/rules.rs (`req:stale-claims/fr-008#1`)
- [x] T009 [US2] Test changes, commits and added files in tests/stale_claims.rs (`req:stale-claims/fr-006#1`, `req:stale-claims/fr-007#1`, `req:stale-claims/fr-008#1`)
- [x] T010 [US2] Ask in assets/skills/specknit-implement/SKILL.md and assets/skills/specknit-auto/SKILL.md, and test that in tests/skills.rs (`req:stale-claims/fr-009#1`)

## Phase 4: Polish

- [x] T011 Update docs/guides/claims.md, docs/guides/order-of-tasks.md, docs/guides/implementation-loop.md, docs/integrations/ci.md, docs/migrations/0.8.md and docs/reference/commands.md

## Dependencies & Execution Order

Phases run in order.
