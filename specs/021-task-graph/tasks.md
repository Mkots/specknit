# Tasks: Task graph

**Input**: Design documents from `/specs/021-task-graph/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundational

- [x] T001 Read prerequisites and share the order of phases in src/context/tasks.rs, src/context/mod.rs and tests/context.rs (`req:task-graph/fr-001#1`)
- [x] T002 Build the order in src/task_graph/order.rs (`req:task-graph/fr-002#1`)

## Phase 2: User Story 3 - Notice a broken plan (P1)

- [x] T003 [US3] Test broken plans and points to review in tests/task_graph.rs (`req:task-graph/fr-003#1`, `req:task-graph/fr-008#1`)
- [x] T004 [US3] Find them in src/task_graph/problems.rs (depends on T002) (`req:task-graph/fr-003#1`, `req:task-graph/fr-008#1`)

## Phase 3: User Story 1 - Know what to start next (P1)

- [x] T005 [US1] Test order, states and groups in tests/task_graph.rs (`req:task-graph/fr-001#1`, `req:task-graph/fr-002#1`, `req:task-graph/fr-004#1`, `req:task-graph/fr-005#1`, `req:task-graph/fr-009#1`)
- [x] T006 [US1] Pick the groups in src/task_graph/schedule.rs (depends on T002) (`req:task-graph/fr-004#1`, `req:task-graph/fr-005#1`)
- [x] T007 [US1] Load the plan in src/task_graph/mod.rs, show it in src/task_graph/report.rs and add the command in src/cli/ (depends on T004, T006) (`req:task-graph/fr-009#1`)

## Phase 4: User Story 2 - See the whole plan (P1)

- [x] T008 [US2] Test waves and the graph in tests/task_graph.rs (`req:task-graph/fr-006#1`, `req:task-graph/fr-007#1`, `req:task-graph/fr-011#1`)
- [x] T009 [US2] Preview the waves in src/task_graph/schedule.rs (depends on T006) (`req:task-graph/fr-006#1`)
- [x] T010 [US2] Show the graph in src/task_graph/report.rs and src/task_graph/mermaid.rs (depends on T007) (`req:task-graph/fr-007#1`, `req:task-graph/fr-011#1`)

## Phase 5: Polish

- [x] T011 [P] Explain and use the commands in assets/templates/tasks-template.md, assets/skills/ and tests/skills.rs (`req:task-graph/fr-010#1`)
- [x] T012 [P] Describe the commands and the migration in README.md, SECURITY.md and CONTRIBUTING.md
- [x] T013 Run the commands on the task lists of this repository, then the tests, `specknit lint`, `trace` and `verify`

## Dependencies & Execution Order

Phases run in order. User stories 1 and 2 use the results of story 3.
