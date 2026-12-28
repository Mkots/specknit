# Tasks: Website

**Input**: Design documents from `/specs/038-site/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Setup

- [X] T001 Record the decision for Astro in .specify/memory/adr/0004-build-the-website-with-astro.md and the stack in .specify/memory/stack.md
- [X] T002 Add the package in site/package.json and pnpm-workspace.yaml, with site/astro.config.ts and site/playwright.config.ts
- [X] T003 Build and test it with scripts/tasks/site.sh and mise.toml, and expect its report in specknit.toml

## Phase 2: User Story 1 - Understand specknit within a minute (P1)

- [X] T004 [US1] Test the first screen, copying, the animation, the switch and the page without JavaScript in site/tests/first-minute.spec.ts (`req:site/fr-001#3` (tag), `req:site/fr-002#1` (tag), `req:site/fr-004#1` (tag), `req:site/fr-005#1` (tag), `req:site/fr-006#1` (tag))
- [X] T005 [US1] Test the terminal and the samples against specknit in tests/site.rs (`req:site/fr-003#2` (tag), `req:site/fr-013#1` (tag))
- [X] T006 [US1] Write the first screen in site/src/content/hero.ts and site/src/components/Hero.astro (`req:site/fr-001#3` (tag))
- [X] T007 [US1] Copy the command in site/src/scripts/copy.ts (`req:site/fr-002#1` (tag), `req:site/fr-006#1` (tag))
- [X] T008 [US1] Show the output of site/src/content/trace.txt with site/src/content/terminal.ts and site/src/styles/terminal.css (`req:site/fr-003#2` (tag), `req:site/fr-004#1` (tag))
- [X] T009 [US1] Switch the revision in site/src/styles/thread.css and site/src/components/Thread.astro (`req:site/fr-005#1` (tag), `req:site/fr-006#1`)

## Phase 3: User Story 2 - Decide whether it fits (P2)

- [X] T010 [US2] Test the features, the comparison and the links in site/tests/decide.spec.ts (`req:site/fr-007#3` (tag), `req:site/fr-008#2` (tag))
- [X] T011 [US2] Test small screens, accessibility and foreign requests in site/tests/everyone.spec.ts (`req:site/fr-009#1` (tag), `req:site/fr-010#1` (tag), `req:site/fr-011#2` (tag))
- [X] T012 [US2] Write the features and the comparison in site/src/content/fit.ts (`req:site/fr-007#3` (tag))
- [X] T013 [US2] Collect the links in site/src/content/links.ts (`req:site/fr-008#2` (tag))
- [X] T014 [US2] Adapt the layout to small screens and the keyboard in site/src/styles/layout.css and site/src/styles/base.css, with fonts of our own in site/src/styles/fonts.css (`req:site/fr-009#1` (tag), `req:site/fr-010#1` (tag), `req:site/fr-011#2` (tag))

## Phase 4: User Story 3 - Keep the page current (P3)

- [X] T015 [US3] Publish the tested build in .github/workflows/site.yml, and run the tests in .github/workflows/ci.yml (`req:site/fr-012#1` (tag))

## Phase 5: Polish

- [X] T016 Cover the lock file in mise.toml, and describe the task and the site in CONTRIBUTING.md
- [X] T017 Link the site at the top of README.md
- [X] T018 Run all tests, `specknit lint`, `specknit trace` and `specknit gate`, and expect them to pass

## Phase 6: Convergence

- [X] T019 Close the gaps that the review of the tests found: the terminal on the page, the shift of the layout, texts without a script, more widths and the focus, in site/tests/first-minute.spec.ts, site/tests/decide.spec.ts, site/tests/everyone.spec.ts and tests/site.rs (`req:site/fr-003#2`, `req:site/fr-004#1`, `req:site/fr-006#1`, `req:site/fr-009#1`, `req:site/fr-010#1`, `req:site/fr-013#1`)
- [X] T020 Run tests/site.rs before the publication in .github/workflows/site.yml (`req:site/fr-012#1`)

## Phase 7: Analytics, icon and accent color

- [X] T021 Test the banner and the analytics in site/tests/consent.spec.ts, and the page without consent in site/tests/everyone.spec.ts (`req:site/fr-011#2` (tag), `req:site/fr-014#1` (tag), `req:site/fr-015#1` (tag))
- [X] T022 Ask for consent in site/src/scripts/consent.ts and site/src/components/Consent.astro (`req:site/fr-014#1` (tag))
- [X] T023 Count visits in site/src/scripts/analytics.ts (`req:site/fr-015#1` (tag), `req:site/fr-011#2`)
- [X] T024 Use the color and the icon of the owner in site/src/styles/base.css and site/public/ (`req:site/fr-010#1`)
- [X] T025 Describe the data in site/src/content/privacy.ts and test it in site/tests/consent.spec.ts (`req:site/fr-016#1` (tag))
- [X] T026 Add the code of Google Search Console in site/src/content/privacy.ts and test it in site/tests/consent.spec.ts (`req:site/fr-017#1` (tag))

## Phase 8: A page that convinces (issue 93)

- [X] T027 Test the first screen, both runs in the terminal, the problems, the way to the first trace and the barrier in site/tests/first-minute.spec.ts, site/tests/decide.spec.ts and tests/site.rs (`req:site/fr-001#3` (tag), `req:site/fr-003#2` (tag), `req:site/fr-018#1` (tag), `req:site/fr-019#1` (tag), `req:site/fr-020#1` (tag))
- [X] T028 Say what the visitor gains in site/src/content/hero.ts, and link the example and the releases in site/src/components/Hero.astro (`req:site/fr-001#3` (tag))
- [X] T029 Show the run before the change from site/src/content/trace-linked.txt in site/src/content/terminal.ts and site/src/components/Terminal.astro (`req:site/fr-003#2` (tag), `req:site/fr-004#1`)
- [X] T030 Name the problems and the answers in site/src/content/problems.ts and site/src/components/Problems.astro (`req:site/fr-018#1` (tag))
- [X] T031 Move the way to the first trace up, with the example and the barrier, in site/src/content/start.ts and site/src/components/Start.astro (`req:site/fr-019#1` (tag), `req:site/fr-020#1` (tag))
- [X] T032 Word the features by what they are good for in site/src/content/fit.ts (`req:site/fr-007#3`)

## Phase 9: Verification for AI-assisted development (issue 121)

- [X] T033 Test the promise in site/tests/first-minute.spec.ts, site/tests/decide.spec.ts and tests/site.rs (`req:site/fr-001#3` (tag), `req:site/fr-007#3` (tag), `req:site/fr-021#1` (tag))
- [X] T034 Write it in site/src/content/hero.ts and site/src/components/Hero.astro (`req:site/fr-001#3` (tag), `req:site/fr-021#1` (tag))
- [X] T035 Say in site/src/content/fit.ts and site/src/components/Comparison.astro what needs Claude Code (`req:site/fr-007#3` (tag))
- [X] T036 Use the same words in README.md, npm/launcher/README.md, npm/build.mjs and Cargo.toml (`req:site/fr-021#1`)

## Phase 10: The states of a feature (issue 122)

- [X] T037 Record the states in site/src/content/states/, and compare them with specknit in tests/site.rs (`req:site/fr-022#1` (tag))
- [X] T038 Test the steps, the keyboard, small screens and the page without JavaScript in site/tests/states.spec.ts (`req:site/fr-022#1` (tag))
- [X] T039 Show the states with site/src/content/states.ts, site/src/components/States.astro and site/src/styles/states.css (`req:site/fr-022#1` (tag))

## Phase 11: Preview of a link

- [X] T040 Test the picture on the page and in the documentation in site/tests/preview.spec.ts (`req:site/fr-023#1` (tag))
- [X] T041 Describe the picture in site/src/content/preview.ts, and use it in site/src/pages/index.astro and site/astro.config.ts (`req:site/fr-023#1` (tag))

## Phase 12: The code in the components (issue 192)

- [X] T042 Move the texts, styles and scripts of the sections, with their tags, into site/src/components/ and site/src/pages/index.astro. The files in site/src/scripts/ and most of those in site/src/content/ and site/src/styles/, which the tasks above name, are gone (`req:site/fr-007#3`, `req:site/fr-013#1`)
- [X] T043 Check the types in the components with site/tsconfig.json and site/package.json (`req:site/fr-014#1`)

## Phase 13: The video

- [X] T044 Test the video, the keyboard and the page without JavaScript in site/tests/first-minute.spec.ts (`req:site/fr-024#1` (tag))
- [X] T045 Show the video of demo/ with site/src/components/Demo.astro, site/public/demo.mp4 and site/public/demo.jpg (`req:site/fr-024#1` (tag))

## Dependencies & Execution Order

Phases run in order. User story 1 alone is a page that can be published. The outcomes on GitHub Pages are checked after the merge.
