# Tasks: One gate for all checks

**Input**: Design documents from `/specs/031-gate/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundation

- [x] T001 Load the shared evidence once in src/verify/shared.rs and use it in src/scenarios/, src/edges/ and src/auto/closing.rs (`req:gate/fr-001#1`)
- [x] T002 Give the defects of flashtrace by requirement in src/trace/defects.rs (`req:gate/fr-003#1`)
- [x] T003 Read the settings in src/config/ and show them in src/check.rs (`req:gate/fr-007#2`)

## Phase 2: User Story 1 - See every lost assurance in one place (P1)

- [x] T004 [US1] Test each check in tests/gate.rs (`req:gate/fr-001#1`, `req:gate/fr-003#1`, `req:gate/fr-004#1`, `req:gate/fr-005#1`, `req:gate/fr-006#1`, `req:gate/fr-007#2`)
- [x] T005 [US1] Evaluate in src/gate/mod.rs and src/gate/findings.rs (`req:gate/fr-001#1`, `req:gate/fr-003#1`, `req:gate/fr-004#1`, `req:gate/fr-005#1`, `req:gate/fr-006#1`, `req:gate/fr-007#2`)
- [x] T006 [US1] Show the report in src/gate/report.rs and assets/reports/gate.html (`req:gate/fr-008#2`, `req:gate/fr-009#1`)

## Phase 3: User Story 2 - Tell a defect from a check that could not run (P1)

- [x] T007 [US2] Test verdicts, exit codes and destinations in tests/gate.rs (`req:gate/fr-002#1`, `req:gate/fr-008#2`, `req:gate/fr-009#1`)
- [x] T008 [US2] Add the third outcome in src/error.rs and src/publish/mod.rs (`req:gate/fr-002#1`)

## Phase 4: Polish

- [x] T010 Compare the age of results with what tests rely on in src/gate/mod.rs and tests/gate.rs (`req:gate/fr-010#1`, `req:gate/fr-011#1`)
- [x] T011 Show the kinds of evidence from src/gate/evidence.rs in every output, and test them in tests/gate.rs (`req:gate/fr-012#2`, `req:gate/fr-008#2`)
- [x] T012 Decide the edge cases in specs/031-gate/edges.md, and test them and the gaps that a review of the assertions found in tests/gate.rs (`req:gate/fr-002#1`, `req:gate/fr-003#1`, `req:gate/fr-004#1`, `req:gate/fr-005#1`, `req:gate/fr-006#1`, `req:gate/fr-009#1`, `req:gate/fr-010#1`)
- [x] T013 Tell a review that does not concern a requirement from one that nobody asked for in src/gate/mod.rs, and show the evidence of each requirement in assets/reports/gate.html (`req:gate/fr-007#2`, `req:gate/fr-012#2`)
- [x] T009 Describe the command in README.md, SECURITY.md and CONTRIBUTING.md

## Dependencies & Execution Order

Phases run in order.
