# Scenarios: One gate for all checks

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature gate` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Run the gate: the whole project is evaluated, and no file changes | success | yes | FR-001 | | test:gate/fr-001 | | no |
| Have several defects and a report that cannot be read: the verdict is `error`, and every defect is still named | failure | yes | FR-002 | | test:gate/fr-002 | | no |
| Have a broken link in another feature: the gate names it at its requirement | failure | yes | FR-003 | | test:gate/fr-003 | | no |
| Have a failed test, an outdated one and no report: the first two are defects, and the last is an error | failure | yes | FR-004 | | test:gate/fr-004 | | no |
| Let an outcome lack its result in one project: the gate fails until the outcome is settled | failure | yes | FR-005 | | test:gate/fr-005 | | no |
| Change a reviewed test and pass it again: the gate still calls the review outdated | failure | yes | FR-006 | | test:gate/fr-006 | | no |
| Run the gate without scenarios: the check is not configured and does not fail, unless the settings demand it | empty | yes | FR-007 | | test:gate/fr-007 | | no |
| Read the report: the first line names the policy, the text has the findings, and the JSON every requirement | success | yes | FR-008 | | test:gate/fr-008 | | no |
| Ask for an HTML report and the report to GitHub Actions: both have the verdict of the gate | success | yes | FR-009 | | test:gate/fr-009 | | no |
| Change the test data after the run: the passed result no longer counts | change | yes | FR-010 | | test:gate/fr-010 | | no |
| Ask the gate and the single commands about the same project: they agree | success | yes | FR-011 | | test:gate/fr-011 | | no |
| Look at the evidence of a requirement: what nobody measured is not shown as absent | success | yes | FR-012 | | test:gate/fr-012 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
