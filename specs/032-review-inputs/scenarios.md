# Scenarios: Reviews that know what a test relies on

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature review-inputs` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Weaken an assertion in another package that a test uses through a fixture: it is an input of the test | change | yes | FR-001 | | test:review-inputs/fr-001 | | no |
| Change the code under test: the review stays current | change | yes | FR-002 | | test:review-inputs/fr-002 | | no |
| Change another test in the same file: it is no input, while a helper of the test is | change | yes | FR-003 | | test:review-inputs/fr-003 | | no |
| Change a function that a Rust test uses, in its file or in another module: the review is stale, while other items of the module do not matter | change | yes | FR-004 | | test:review-inputs/fr-004 | | no |
| Declare the files that a test loads in an unusual way: the doubt is settled | success | yes | FR-005 | | test:review-inputs/fr-005 | | no |
| Import something that cannot be resolved: the review is unverifiable, and the place is named | failure | yes | FR-006 | | test:review-inputs/fr-006 | | no |
| Use a review that was recorded without inputs: it counts only after a person renewed it | change | yes | FR-007 | | test:review-inputs/fr-007 | | no |
| Change a helper of a reviewed test: the preview names the helper and the way to it | change | yes | FR-008 | | test:review-inputs/fr-008 | | no |
| Import through an alias, a re-export or a package of the workspace: the source is found, and a manifest that leads out of the project is a doubt | success | yes | FR-009 | | test:review-inputs/fr-009 | | no |
| Change a setup file of the runner: it is an input of the tests that run with it | change | yes | FR-010 | | test:review-inputs/fr-010 | | no |
| Load data with a glob or a dynamic import: the loaded files are inputs | change | yes | FR-011 | | test:review-inputs/fr-011 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
