# Tasks: Areas of the product

**Input**: Design documents from `/specs/055-areas/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - Find the commands that matter (P1)

- [x] T001 [US1] Test the groups of the help in tests/cli.rs (`req:areas/fr-001#1`)
- [x] T002 [US1] Write the help from the areas in src/cli/areas.rs (`req:areas/fr-001#1`)

## Phase 2: User Story 2 - Add a command (P2)

- [x] T003 [US2] Compare the areas with the commands of clap in tests/cli.rs (`req:areas/fr-002#1`)
- [x] T004 [US2] Place every command in src/cli/areas.rs (`req:areas/fr-002#1`)
- [x] T005 [US2] Compare docs/reference/commands.md with the help in tests/cli.rs (`req:areas/fr-003#2`)

## Phase 3: Polish

- [x] T006 Divide the commands in docs/reference/commands.md, and describe the areas and the freeze in CONTRIBUTING.md
- [x] T007 Amend principle VI in .specify/memory/constitution.md

## Phase 4: Core on its own (issue 121)

- [X] T008 [US1] Test a project without the skills in tests/documentation.rs (`req:areas/fr-004#1` (tag))
- [X] T009 [US1] Describe it in docs/guides/without-the-skills.md (`req:areas/fr-004#1`)

## Dependencies & Execution Order

Phases run in order.
