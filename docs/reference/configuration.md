# Configuration

`specknit.toml` in the root of the project has the settings that a team shares. The file is optional.

```toml
# shared by both profiles
[reports.github_actions]
enabled = false

[profiles.local.lint]
fail_on = "error"

[profiles.ci.lint]
fail_on = "warning"

[profiles.ci.reports.github_actions]
enabled = true
```

| Setting | Values | Default |
|---|---|---|
| `lint.fail_on` | `"error"`: only errors make `lint` fail. `"warning"`: warnings do too | `"error"` |
| `reports.github_actions.enabled` | `true` has the effect of `--github-actions`, see [Reports](../integrations/reports.md) | `false` |
| `reports.codeowners.enabled` | `true` shows who owns the findings, see [Code owners](../integrations/reports.md#code-owners) | `false` |
| `reports.codeowners.format` | `"github"` or `"gitlab"`. Required to enable the lookup | none |
| `reports.codeowners.path` | The file to use, relative to the root of the repository | the platform's locations |
| `approvals` | Who has to approve which files, see [Approvals](../security/approvals.md). The same in both profiles | not enabled |
| `coordination.require_signatures`, `coordination.max_active`, `coordination.members` | *Since 0.8.0.* Who can [claim tasks](../guides/claims.md#settings), and how many at a time. Only the settings on the main branch of the remote count. The same in both profiles | `false`, no limit, no members |
| `coordination.verifiers` | *Since 0.9.0.* The public SSH keys of those whose verdict about a change counts as attested, a list for each name. No name or key can also be in `members`. The same in both profiles | none |
| `coordination.minimum_enforcement` | *Since 0.9.0.* The lowest level at which claimed work may be integrated: `"advisory"`, `"checked"` or `"enforced"`. The last two need a verifier. The same in both profiles | `"advisory"` |
| `coordination.enforced_by` | *Since 0.9.0.* What keeps the main branch from moving without a verdict: `"hook"`, or `"forge"` for the rights on a forge, which specknit cannot see. The same in both profiles | `"hook"` |
| `coordination.agents` | *Since 0.9.0.* The members whose key a program uses. They cannot review for a rule with `require_person`. The same in both profiles | none |
| `coordination.reviews` | *Since 0.9.0.* A list of tables with `paths`, `reviewers` and `require_person`: [which files need a signed review by somebody else](../guides/review-of-a-change.md#settings). Only the settings of the trusted base count. The same in both profiles | none |
| `scenarios.require_current_review` | `true` accepts only [recorded reviews](../verification/scenarios.md#reviews-of-scenarios) that are current, not the column Reviewed. The same in both profiles | `false` |
| `scenarios.inputs` | A list of tables with `of` and `paths`: files that tests rely on although their source does not say so, see [What a test relies on](../verification/scenarios.md#what-a-test-relies-on). The same in both profiles | none |
| `policy` | *Since 0.4.0.* What `specknit gate` demands of each requirement: `"basic"`, `"standard"`, `"strict"`, or a table with single rules and exemptions, see [Policies](../verification/policies.md) | `"basic"` |
| `adoption.mode` | *Since 0.4.0.* `"new-and-changed"` or `"new"`: `specknit gate` demands a requirement for each source file that is not a recorded gap, see [An existing project](../guides/existing-project.md). The same in both profiles | not enabled |
| `impact.documentation`, `impact.runtime_inputs`, `impact.global_inputs` | *Since 0.4.0.* Lists of patterns that say what a change of a file means, see [Only what a change affects](../verification/gate.md#only-what-a-change-affects). The same in both profiles | none |
| `gate.require_scenarios`, `gate.require_edges` | `true` makes `specknit gate` fail for a feature with requirements and without `scenarios.md` or `edges.md` | `false` |
| `gate.require_evaluation` | *Since 0.4.0.* A list of patterns, such as `"src/**"`. `gate --base` fails if such a file changed and no requirement was evaluated | none |
| `export.aliases` | Names of a studied application that no exported document may contain, see [Export](../guides/rewrite.md#export). The same in both profiles | none, which blocks the export of a project with a ledger |
| `parity.baseline`, `parity.target` | The test projects that ran against each of two systems, see [Parity](../guides/rewrite.md#parity). The same in both profiles | none |
| `untraced.strict` | `true` has the effect of `--strict`, see [Files without a requirement](../guides/files-without-a-requirement.md) | `false` |
| `verify.reports` | A list of tables with `runner`, `results` and `root`, and for the runner `specknit` also `source`, `projects`, `shards` and, since 0.4.0, `coverage`, see [Several reports](../verification/test-results.md#several-reports). Since 0.7.0, `task` names [the script that writes the report](../verification/focused-test-runs.md#which-task-writes-a-report). The paths start at the root of the project. A list in the profile replaces the whole list, and the options of `verify` choose [one of them](../verification/test-results.md#one-of-several-reports) | The default reports that exist |
| `verify.matrix` | Since 0.4.0. A list of tables with `features`, `projects` and `reason`: [where the tests of these features have to pass](../verification/test-results.md#every-project-of-a-runner). A list in the profile replaces the whole list | none, `coverage` of each report counts |
| `verify.require_fingerprint` | Since 0.4.0. Whether results have to prove [which files were tested](../verification/test-results.md#the-files-that-were-tested), and that they are of the commit that is checked out | `false` |
| `verify.retries.policy` | Since 0.4.0. What to make of [tests that passed only when they were repeated](../verification/test-results.md#flaky-tests): `allow`, `fail` or `threshold` | `allow` |
| `verify.retries.max_flaky_percent` | Since 0.4.0. The largest share for `threshold`, from 0 to 100 with up to two decimals | none |
| `verify.evidence.path` | The directory with [execution evidence](../verification/rust.md#execution-evidence), relative to the root of the project | none |
| `verify.evidence.min_hit_percent` | The smallest share of hits, from 0 to 100 with up to two decimals. Needs a `path` | none, gaps are only shown |

## Profiles

The profile is `local` unless you pass `--profile ci`, also in CI. A workflow opts in, and the same command reproduces
the result on your computer:

```yaml
- run: specknit --profile ci lint
- run: specknit --profile ci trace
- run: specknit --profile ci gate
```

A value comes from the first place that has it: the options of the command (`--github-actions`, `--no-github-actions`),
the selected profile, the shared tables, the default. `specknit check` shows the file it found, the profile and the
resulting values. An unknown key or an invalid value is an error, exit code `2`, in either profile.

If a project has no `.specify/`, the nearest directory upwards with a `specknit.toml` counts as its root.
