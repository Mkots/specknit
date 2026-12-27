# Tasks: Documentation

**Input**: Design documents from `/specs/049-documentation/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Setup

- [X] T001 Propose Starlight in .specify/memory/adr/0005-publish-the-documentation-with-starlight.md and add it to .specify/memory/stack.md
- [X] T002 Hide docs/ from the trace in .ignore

## Phase 2: User Story 2 - Change the documentation with the code (P2)

- [X] T003 [US2] Test links, old sections, examples and samples in tests/documentation.rs (`req:documentation/fr-002#1` (tag), `req:documentation/fr-003#2` (tag), `req:documentation/fr-004#1` (tag), `req:documentation/fr-005#1` (tag))
- [X] T004 [US2] Move the sections of the README and the pages of the wiki to docs/, and leave a link below each heading in README.md (`req:documentation/fr-003#2`)
- [X] T005 [US2] Repair the samples that the tests found in docs/ (`req:documentation/fr-004#1`)

## Phase 3: User Story 1 - Find out how something works (P1)

- [X] T006 [US1] Test the pages in site/tests/docs.spec.ts (`req:documentation/fr-001#1` (tag), `req:documentation/fr-002#1`, `req:documentation/fr-006#1` (tag), `req:documentation/fr-007#1` (tag), `req:documentation/fr-008#1` (tag))
- [X] T007 [US1] Load docs/ in site/src/content.config.ts, with links and marks in site/src/docs/source.ts (`req:documentation/fr-001#1` (tag), `req:documentation/fr-002#1` (tag), `req:documentation/fr-006#1` (tag), `req:documentation/fr-007#1` (tag))
- [X] T008 [US1] List the pages in site/src/docs/sidebar.ts and name the release in site/src/docs/status.ts (`req:documentation/fr-001#1`, `req:documentation/fr-006#1`)
- [X] T009 [US1] Use the colors of the landing page in site/src/styles/docs.css (`req:documentation/fr-008#1` (tag))
- [X] T010 [US1] Link the documentation from the landing page in site/src/content/links.ts and site/src/content/fit.ts (`req:site/fr-008#2` (tag))

## Phase 4: Polish

- [X] T011 Publish on a change of docs/ in .github/workflows/site.yml, and describe the rules in CONTRIBUTING.md
- [X] T012 Point SECURITY.md, the READMEs in packages/, npm/launcher/ and examples/, and scripts/tasks/versions.sh to the new pages
- [X] T013 Run all tests, `specknit lint`, `specknit trace` and `specknit gate`, and expect them to pass

## Phase 5: A short README (issue 120)

- [X] T014 Test the length, the parts, the commands and the old addresses in tests/documentation.rs (`req:documentation/fr-003#2` (tag), `req:documentation/fr-009#1` (tag))
- [X] T015 Shorten README.md, with the old names at the links to the pages (`req:documentation/fr-003#2`, `req:documentation/fr-009#1`)

## Phase 6: Results of search engines

- [X] T016 Test the titles and the descriptions in site/tests/docs.spec.ts (`req:documentation/fr-010#1` (tag))
- [X] T017 Name the pages in site/src/docs/titles.ts and describe them in site/src/docs/source.ts, and use both in site/src/content.config.ts (`req:documentation/fr-010#1` (tag))

## Dependencies & Execution Order

Phases run in order. The pages in docs/ are of use on GitHub before the website shows them.
