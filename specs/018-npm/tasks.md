# Tasks: Installation from npm

**Input**: Design documents from `/specs/018-npm/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - Install with one command (P1)

- [x] T001 [US1] Test the packages and the launcher in tests/npm.rs (`req:npm/fr-001#1`, `req:npm/fr-002#1`, `req:npm/fr-003#1`, `req:npm/fr-004#1`)
- [x] T002 [US1] Start the executable in npm/launcher/specknit.js (`req:npm/fr-003#1`, `req:npm/fr-004#1`)
- [x] T003 [US1] Make the packages from the archives in npm/build.mjs and npm/targets.mjs (`req:npm/fr-001#1`, `req:npm/fr-002#1`)
- [x] T004 [US1] Install with npm and pnpm in npm/smoke-test.mjs

## Phase 2: User Story 2 - Release for all platforms at once (P2)

- [x] T005 [US2] Test that wrong executables are refused in tests/npm.rs (`req:npm/fr-005#1`)
- [x] T006 [US2] Check the packages in npm/verify.mjs (`req:npm/fr-005#1`)
- [x] T007 [US2] Build for glibc in scripts/package-gnu.sh and for macOS in .github/workflows/ci.yml (`req:npm/fr-009#2`)
- [x] T008 [US2] Publish in .github/workflows/release.yml (`req:npm/fr-006#1`, `req:npm/fr-007#1`, `req:npm/fr-008#1`)
- [x] T009 [US2] Reserve the names and register the workflow in npm/bootstrap.sh (`req:npm/fr-007#1`)

## Phase 3: Polish

- [x] T010 Describe the installation in README.md, and the setup and the release in CONTRIBUTING.md

## Phase 4: The tests on macOS (issue 171)

- [x] T011 Replace `script` and `setsid` in the tests with tests/common/terminal.rs, and use real paths in tests/common/mod.rs (`req:npm/fr-009#2`)
- [x] T012 Run Clippy and the tests on macOS before a release in .github/workflows/ci.yml, and by hand with .github/workflows/release.yml (`req:npm/fr-009#2`)
- [x] T013 Say in CONTRIBUTING.md on which systems the tests run

## Phase 5: Publication at the same time (issue 196)

- [x] T014 [US2] Publish the packages before `specknit` at the same time in .github/workflows/release.yml (`req:npm/fr-010#1`)

## Dependencies & Execution Order

Phases run in order. The outcomes that are checked by hand wait for the first pre-release.
