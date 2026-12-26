# Tasks: Modes of init

**Input**: Design documents from `/specs/051-init-modes/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - Start with little (P1)

- [x] T001 [US1] Test options, skills, next steps and the first trace and gate in tests/init_modes.rs (`req:init-modes/fr-001#1`, `req:init-modes/fr-002#1`, `req:init-modes/fr-006#1`, `req:init-modes/fr-008#1`)
- [x] T002 [US1] Define the modes in src/scaffold/setup.rs and src/scaffold/skills.rs (`req:init-modes/fr-002#1`, `req:init-modes/fr-006#1`)
- [x] T003 [US1] Add the options in src/cli/args.rs (`req:init-modes/fr-001#1`)

## Phase 2: User Story 2 - Take more later (P1)

- [x] T004 [US2] Test every change of the mode, the settings and the preview in tests/init_modes.rs (`req:init-modes/fr-003#1`, `req:init-modes/fr-004#1`, `req:init-modes/fr-005#1`, `req:init-modes/fr-007#1`)
- [x] T005 [US2] Write the policy in src/scaffold/setup.rs (`req:init-modes/fr-004#1`)
- [x] T006 [US2] Plan the skills, the settings and the record in src/scaffold/init.rs (`req:init-modes/fr-003#1`, `req:init-modes/fr-005#1`, `req:init-modes/fr-007#1`)

## Phase 3: Polish

- [x] T007 Let the skills suggest only what is installed, and /specknit-plan offer scenarios if the policy demands them, in assets/skills/
- [x] T008 Describe the modes in docs/, README.md and on the website, and choose the mode of this repository

## Dependencies & Execution Order

Phases run in order.
