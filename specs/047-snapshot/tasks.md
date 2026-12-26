# Tasks: One view of the project

**Input**: Design documents from `/specs/047-snapshot/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundation

- [x] T001 Parse each file once in src/sources/ (`req:snapshot/fr-002#1`)
- [x] T002 Turn the shared parts of the gate into the model in src/snapshot.rs (`req:snapshot/fr-001#1`)

## Phase 2: User Story 1 - The same facts in every command (P1)

- [x] T003 [US1] Compare the answers of the commands in tests/gate.rs (`req:gate/fr-011#2`)
- [x] T004 [US1] Test that a command needs only its own parts in tests/snapshot.rs (`req:snapshot/fr-001#1`)
- [x] T005 [US1] Move all commands to the model in src/cli/mod.rs and the evaluators (`req:snapshot/fr-001#1`, `req:gate/fr-011#2`)

## Phase 3: User Story 2 - No work is done twice (P1)

- [x] T006 [US2] Count what the commands parse in tests/snapshot.rs (`req:snapshot/fr-002#1`, `req:snapshot/fr-003#1`)
- [x] T007 [US2] Share equal files with the base in src/snapshot.rs and src/sources/mod.rs (`req:snapshot/fr-003#1`)
- [x] T008 [US2] Search each configuration once in src/inputs/javascript/settings.rs, and make parts of a file on demand in src/sources/javascript/module.rs (`req:scale/fr-006#1`)

## Phase 4: Polish

- [x] T009 Compare the output of both versions, and publish the new results in benches/README.md
- [x] T010 Record the decision, and update the module map in CONTRIBUTING.md
- [x] T011 Run the tests, `specknit lint` and `specknit trace`

## Dependencies & Execution Order

Phases run in order.
