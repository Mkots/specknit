# Tasks: Dependencies between requirements

**Input**: Design documents from `/specs/014-dependencies/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - State what a requirement relies on (P1)

- [x] T001 [US1] Add the cases to tests/fixtures/conformance/ and test the references in tests/dependencies.rs (`req:dependencies/fr-001#1`, `req:dependencies/fr-002#1`, `req:dependencies/fr-003#1`, `req:dependencies/fr-005#1`)
- [x] T002 [US1] Build the graph in src/trace/graph.rs (`req:dependencies/fr-001#1`, `req:dependencies/fr-002#1`, `req:dependencies/fr-003#1`, `req:dependencies/fr-005#1`)
- [x] T003 [US1] Keep the evidence of dependencies apart in src/trace/requirements.rs (`req:review/fr-003#2`)

## Phase 2: User Story 2 - Follow it through the design (P2)

- [x] T004 [US2] Test forwardings in tests/dependencies.rs (`req:dependencies/fr-004#1`)
- [x] T005 [US2] Follow effective forwardings in src/trace/graph.rs (`req:dependencies/fr-004#1`)

## Phase 3: Polish

- [x] T006 Teach both forms in assets/skills/ and test it in tests/skills.rs (`req:dependencies/fr-006#1`)
- [x] T007 Describe both forms in README.md

## Dependencies & Execution Order

Phases run in order.
