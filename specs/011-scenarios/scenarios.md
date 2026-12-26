# Scenarios: Acceptance scenarios for the web

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature scenarios` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Set up the scenarios twice: the first call makes the document from the template, and the second keeps it | success | yes | FR-001 | | test:scenarios/fr-001 | | no |
| Delete the table, or the whole document: both are errors, and the second says how to create it | validation | yes | FR-002 | | test:scenarios/fr-002 | | no |
| Look at an outcome with code and tests in several packages: all of it is in one view | success | yes | FR-003 | | test:scenarios/fr-003 | | no |
| Test only the accepted payment: the declined one stays open | failure | yes | FR-004 | | test:scenarios/fr-004 | | no |
| Ask for the project `phone` and run only the desktop: the missing result is named | failure | yes | FR-005 | | test:scenarios/fr-005 | | no |
| Name no project for a scenario: it needs those that the settings demand | failure | yes | FR-005 | | test:scenarios/fr-005-inherited | | no |
| Pass a test that nobody reviewed: the scenario is shown as passed and as not reviewed | success | yes | FR-006 | | test:scenarios/fr-006 | | no |
| Read the skills for planning and convergence: neither may confirm a review | authorization | yes | FR-007 | | test:scenarios/fr-007 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
