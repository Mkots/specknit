# Tasks: One plan for all features

**Input**: Design documents from `/specs/058-project-plan/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundational

- [x] T001 Read names with an ID group in src/context/tasks.rs (`req:project-plan/fr-001#1`, `req:task-graph/fr-001#2`)
- [x] T002 Keep the place in a document to its own feature in src/task_graph/order.rs (`req:project-plan/fr-002#1`)
- [x] T003 Put the tasks of several features into one list in src/task_graph/joint.rs (depends on T001, T002) (`req:project-plan/fr-002#1`, `req:project-plan/fr-003#1`, `req:project-plan/fr-010#1`)

## Phase 2: User Story 1 - See what can start in the whole project (P1)

- [x] T004 [US1] Test the answers, the conflicts and the waves of all features in tests/project_plan.rs (`req:project-plan/fr-004#1`, `req:project-plan/fr-005#1`, `req:project-plan/fr-006#1`, `req:project-plan/fr-007#1`)
- [x] T005 [US1] Find conflicts across features in src/task_graph/schedule.rs (`req:project-plan/fr-005#1`)
- [x] T006 [US1] Show the common plan in src/task_graph/report.rs, with `--all` in src/cli/args.rs (`req:project-plan/fr-004#1`, `req:project-plan/fr-006#1`, `req:project-plan/fr-007#1`)
- [x] T007 [US1] Compare the work for 25 and 100 features in tests/scale.rs (`req:project-plan/fr-010#1`)

## Phase 3: User Story 2 - Wait for another feature (P1)

- [x] T008 [US2] Test prerequisites, cycles and names that lead nowhere in tests/project_plan.rs (`req:project-plan/fr-001#1`, `req:project-plan/fr-002#1`, `req:project-plan/fr-003#1`)
- [x] T009 [US2] Name problems across features in src/task_graph/problems.rs (`req:project-plan/fr-003#1`)
- [x] T010 [US2] Show tasks of other features in the diagram in src/task_graph/mermaid.rs (`req:project-plan/fr-002#1`)
- [x] T011 [US2] Say why a run stops in src/auto/status.rs, with a test in tests/auto.rs (`req:project-plan/fr-008#1`)

## Phase 4: Polish

- [x] T012 [P] Explain the form in assets/templates/tasks-template.md and assets/skills/specknit-tasks/SKILL.md (`req:project-plan/fr-009#1`)
- [x] T013 [P] Update docs/guides/order-of-tasks.md and docs/reference/commands.md
- [x] T014 [P] Check the lists of this repository in scripts/tasks/dogfood.sh

## Dependencies & Execution Order

Phases run in order, except that the two user stories do not wait for each other.
