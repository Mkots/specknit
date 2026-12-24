# Tasks: Technology stack and decisions

**Input**: Design documents from `/specs/029-project-memory/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - Write down what is used and why (P1)

- [x] T001 [US1] Test the documents and commands in tests/memory.rs (`req:project-memory/fr-001#1`, `req:project-memory/fr-002#1`, `req:project-memory/fr-003#1`, `req:project-memory/fr-004#1`, `req:project-memory/fr-005#1`, `req:project-memory/fr-006#1`)
- [x] T002 [US1] Write assets/templates/stack-template.md and assets/templates/adr-template.md and install them in src/scaffold/templates.rs (`req:project-memory/fr-001#1`)
- [x] T003 [US1] Read links and headings in src/memory/links.rs (`req:project-memory/fr-003#1`)
- [x] T004 [US1] Create and show the stack in src/memory/stack.rs (`req:project-memory/fr-002#1`, `req:project-memory/fr-003#1`)
- [x] T005 [US1] Read, create, list and show decisions in src/memory/adr.rs and src/memory/register.rs (`req:project-memory/fr-004#1`, `req:project-memory/fr-005#1`, `req:project-memory/fr-006#1`)

## Phase 2: User Story 2 - Find the decision before a change (P1)

- [x] T006 [US2] Test the selection, the context, the brief and the query in tests/memory.rs (`req:project-memory/fr-009#1`, `req:project-memory/fr-010#1`, `req:project-memory/fr-011#1`, `req:project-memory/fr-012#1`)
- [x] T007 [US2] Select by links in src/memory/relevant.rs (`req:project-memory/fr-009#1`)
- [x] T008 [US2] Show it in src/context/mod.rs, src/context/brief/mod.rs and src/query/mod.rs (`req:project-memory/fr-010#1`, `req:project-memory/fr-011#1`, `req:project-memory/fr-012#1`)

## Phase 3: User Story 4 - Keep the records sound (P2)

- [x] T009 [US4] Test the findings in tests/memory.rs (`req:project-memory/fr-007#1`, `req:project-memory/fr-008#1`)
- [x] T010 [US4] Report them in src/lint/memory.rs and src/lint/rules.rs (`req:project-memory/fr-007#1`, `req:project-memory/fr-008#1`)

## Phase 4: User Story 3 - Let the agent help without deciding (P2)

- [x] T011 [US3] Test the skills in tests/skills.rs (`req:project-memory/fr-013#1`, `req:project-memory/fr-014#1`, `req:project-memory/fr-015#1`)
- [x] T012 [US3] Write assets/skills/specknit-stack/SKILL.md and assets/skills/specknit-adr/SKILL.md and install them in src/scaffold/skills.rs (`req:project-memory/fr-013#1`, `req:project-memory/fr-014#1`)
- [x] T013 [US3] Update the other skills in assets/skills/ (`req:project-memory/fr-015#1`)

## Phase 5: Polish

- [x] T014 Test the way of a decision to its successor in tests/memory.rs (`req:project-memory/sc-001#1`)
- [x] T015 Record the stack of specknit in .specify/memory/stack.md and the choice of tree-sitter in .specify/memory/adr/0001-discover-javascript-tests-with-tree-sitter.md
- [x] T016 Describe the documents, the commands and optional signatures in README.md, SECURITY.md and CONTRIBUTING.md
- [x] T017 Run the tests, `specknit lint`, `specknit trace` and `specknit verify`

## Dependencies & Execution Order

Phases run in order.
