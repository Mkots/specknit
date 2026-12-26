# Tasks: Weaker checks are visible

**Input**: Design documents from `/specs/043-policy-diff/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - See what a change does to the checks (P1)

- [x] T001 [US1] Test the comparison in tests/policy_diff.rs (`req:policy-diff/fr-001#6`, `req:policy-diff/fr-002#3`, `req:policy-diff/fr-003#1`, `req:policy-diff/fr-004#1`)
- [x] T002 [US1] Compare the settings in src/policy_diff/settings.rs (`req:policy-diff/fr-001#6`)
- [x] T003 [US1] Compare the documents in src/policy_diff/documents.rs (`req:policy-diff/fr-002#3`, `req:policy-diff/fr-003#1`)
- [x] T004 [US1] Show the result in src/policy_diff/report.rs (`req:policy-diff/fr-004#1`)

## Phase 2: User Story 2 - Nobody weakens the checks alone (P1)

- [x] T005 [US2] Test the rule in tests/policy_diff.rs (`req:policy-diff/fr-005#1`, `req:policy-diff/fr-006#1`)
- [x] T006 [US2] Add the rule in src/policy/mod.rs, src/config/policy.rs and src/gate/mod.rs (`req:policy-diff/fr-005#1`, `req:policy-diff/fr-006#1`, `req:policy/fr-001#4`)

## Phase 3: Polish

- [x] T007 Use the rule in specknit.toml and scripts/tasks/dogfood.sh, and describe it in docs/security/weaker-checks.md and SECURITY.md

## Phase 4: The record of the gaps

- [x] T008 Test the mode and the record in tests/policy_diff.rs (`req:policy-diff/fr-001#6`, `req:policy-diff/fr-007#1`)
- [x] T009 Compare the mode in src/policy_diff/settings.rs, and the record in src/policy_diff/adoption.rs (`req:policy-diff/fr-001#6`, `req:policy-diff/fr-007#1`)
- [x] T010 Describe it in docs/security/weaker-checks.md

## Phase 5: Another place of the results

- [x] T011 Test `results`, `root`, `runner` and the path of the evidence in tests/policy_diff.rs, and the attack in tests/invariants/policy.rs (`req:policy-diff/fr-001#6`, `req:invariants/fr-005#3`)
- [x] T012 List them as weaker in src/policy_diff/settings.rs (`req:policy-diff/fr-001#6`)
- [x] T013 Describe it in docs/security/weaker-checks.md, SECURITY.md and docs/migrations/0.5.md

## Phase 6: Rules that overlap

- [x] T014 Test narrower, wider, overlapping and separate patterns in tests/policy_diff.rs, and a new signer against a trusted base in tests/invariants/policy.rs (`req:policy-diff/fr-001#6`, `req:invariants/fr-005#3`)
- [x] T015 Compare patterns in src/approval/coverage.rs, and use that in src/policy_diff/settings.rs (`req:policy-diff/fr-001#6`)

## Phase 7: Bindings

- [x] T016 Test a removed file, requirement and pattern, another relation and a new binding in tests/policy_diff.rs (`req:policy-diff/fr-002#3`)
- [x] T017 Compare `bindings.toml` in src/policy_diff/documents.rs (`req:policy-diff/fr-002#3`)

## Dependencies & Execution Order

Phases run in order.
