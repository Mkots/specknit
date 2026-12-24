# Tasks: Implementation loop

**Input**: Design documents from `/specs/026-auto/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundational

- [x] T001 [P] Pick groups next to running and set-aside tasks in src/task_graph/schedule.rs, src/task_graph/report.rs and src/task_graph/mod.rs (`req:auto/fr-003#1`)
- [x] T002 [P] Keep the record, its lock and the controller in src/auto/record.rs (`req:auto/fr-002#1`)
- [x] T003 [P] Record and compare the working tree in src/auto/snapshot.rs and src/git.rs (`req:auto/fr-004#1`)

## Phase 2: User Story 1 - Implement an agreed feature in one go (P1)

- [x] T004 [US1] Test the start, the scope, the acceptance and the end in tests/auto.rs (`req:auto/fr-001#1`, `req:auto/fr-004#1`, `req:auto/fr-005#1`, `req:auto/fr-006#1`, `req:auto/fr-010#1`, `req:auto/fr-011#1`)
- [x] T005 [US1] Check the feature in src/auto/preflight.rs and start in src/auto/mod.rs (`req:auto/fr-001#1`, `req:auto/fr-015#1`)
- [x] T006 [US1] Compare the changes with the scope in src/auto/scope.rs (`req:auto/fr-005#1`)
- [x] T007 [US1] Begin and accept tasks in src/auto/attempts.rs (`req:auto/fr-006#1`)
- [x] T008 [US1] Compute the next step in src/auto/status.rs and show it in src/auto/report.rs (`req:auto/fr-003#1`, `req:auto/fr-012#1`)
- [x] T009 [US1] Record the rounds and check the end in src/auto/closing.rs (`req:auto/fr-010#1`, `req:auto/fr-011#1`)
- [x] T019 [US1] Add the commands in src/cli/args.rs and src/cli/auto.rs, and test them in tests/auto.rs (`req:auto/fr-015#1`, `req:auto/fr-016#1`)

## Phase 3: User Story 2 - Stop instead of going in circles (P1)

- [x] T010 [US2] Test the limits and the report in tests/auto.rs (depends on T009) (`req:auto/fr-003#1`, `req:auto/fr-007#1`, `req:auto/fr-012#1`)
- [x] T011 [US2] Record failures and set tasks aside in src/auto/attempts.rs (`req:auto/fr-007#1`)

## Phase 4: User Story 3 - Go on after an interruption (P1)

- [x] T012 [US3] Test the resumption and outdated acceptances in tests/auto.rs (depends on T011) (`req:auto/fr-002#1`, `req:auto/fr-008#1`, `req:auto/fr-009#1`)
- [x] T013 [US3] Reconcile the record with the files in src/auto/resume.rs (`req:auto/fr-008#1`)
- [x] T014 [US3] Find outdated acceptances in src/auto/stale.rs (`req:auto/fr-009#1`)

## Phase 5: Skill and documentation

- [x] T015 [P] Write the skill in assets/skills/specknit-auto/SKILL.md, install it in src/scaffold/skills.rs and test it in tests/skills.rs (`req:auto/fr-013#1`)
- [x] T016 [P] Add the project for trying it in tests/fixtures/auto/ and go through it in tests/auto_walkthrough.rs (`req:auto/fr-014#1`)
- [x] T017 [P] Describe the commands and the workflow in README.md, SECURITY.md and CONTRIBUTING.md
- [x] T018 Try the skill with subagents in the example project, then run the tests, `specknit lint`, `trace`, `verify` and `untraced`

## Dependencies & Execution Order

Phases run in order. The user stories share src/auto/ and tests/auto.rs, so they run one after the other.
