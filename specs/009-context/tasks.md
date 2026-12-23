# Tasks: Context for agents

**Input**: Design documents from `/specs/009-context/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - Work on two features side by side (P1)

- [x] T001 [US1] Test named features in tests/context.rs (`req:context/fr-001#1`)
- [x] T002 [US1] Choose the feature in src/feature/active.rs (`req:context/fr-001#1`)

## Phase 2: User Story 2 - Resume a task (P1)

- [x] T003 [US2] Test the context in tests/context.rs (`req:context/fr-002#1`, `req:context/fr-003#1`, `req:context/fr-004#1`, `req:context/fr-005#1`, `req:context/fr-006#1`)
- [x] T004 [US2] Read tasks in src/context/tasks.rs (`req:context/fr-003#1`)
- [x] T005 [US2] Find sections and questions in src/context/sections.rs (`req:context/fr-004#1`, `req:context/fr-006#1`)
- [x] T006 [US2] Combine them and warn in src/context/mod.rs (`req:context/fr-002#1`, `req:context/fr-005#1`)
- [x] T007 [US2] Use the command in assets/skills/ and test it in tests/skills.rs (`req:context/fr-007#1`)

## Phase 3: Polish

- [x] T008 Describe the command in README.md, SECURITY.md and CONTRIBUTING.md

## Dependencies & Execution Order

Phases run in order.
