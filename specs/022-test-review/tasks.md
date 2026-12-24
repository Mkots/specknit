# Tasks: Review of assertions

**Input**: Design documents from `/specs/022-test-review/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - Find a test that checks the wrong outcome (P1)

- [x] T001 [US1] Write the example project and its expected findings in tests/fixtures/test-review/ (`req:test-review/fr-009#1`)
- [x] T002 [US1] Check the expectation with mutations in tests/test_review.rs (`req:test-review/fr-009#1`)
- [x] T003 [US1] Write the skill in assets/skills/specknit-review-tests/SKILL.md and install it in src/scaffold/skills.rs (`req:test-review/fr-001#1`)
- [x] T004 [US1] Test its rules in tests/skills.rs (`req:test-review/fr-001#1`, `req:test-review/fr-003#1`, `req:test-review/fr-004#1`, `req:test-review/fr-005#1`, `req:test-review/fr-006#1`, `req:test-review/fr-007#1`)

## Phase 2: User Story 2 - Review the tests of a pull request (P1)

- [x] T005 [US2] Test the scope of a branch that changes only a test and a helper in tests/test_review.rs (`req:test-review/fr-002#1`)

## Phase 3: User Story 3 - Act on the findings (P2)

- [x] T006 [US3] Use the findings in assets/skills/specknit-converge/SKILL.md and test that in tests/skills.rs (`req:test-review/fr-008#1`)

## Phase 4: Polish

- [x] T007 Try the skill on the example project with a fresh agent and note the result in tests/fixtures/test-review/README.md
- [x] T008 Describe the skill in README.md, SECURITY.md and CONTRIBUTING.md

## Dependencies & Execution Order

Phases run in order.
