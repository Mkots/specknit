# Policies

A policy says what `specknit gate` demands of each requirement. One word in `specknit.toml` selects it:

```toml
policy = "standard"

[profiles.ci]
policy = "strict"
```

*Since 0.4.0.*

| Rule | `basic` | `standard` | `strict` |
|---|---|---|---|
| Links, results of the tests that are needed, their age, recorded reviews | always | always | always |
| `require_passing_tests`: at least one test | – | yes | yes |
| `require_revision_on_change`: a [new revision for a changed text](../guides/revisions.md) | warning | yes | yes |
| `require_removal_record`: a [record for a removed requirement](../guides/history.md#the-gate-demands-a-record). On your computer a warning at most. *Since 0.5.0* | yes | yes | yes |
| `require_approved_policy`: a trusted person agreed to [weaker checks](../security/weaker-checks.md) | – | warning | yes |
| `require_scenarios`: at least one [scenario](scenarios.md) that applies | – | yes | yes |
| `require_edges`: at least one [edge case](../guides/edge-cases.md) | – | – | yes |
| `require_current_review`: a current [review](scenarios.md#reviews-of-scenarios) of each scenario that applies, and at least one | – | – | yes |
| `require_resolved_dependencies`: it is known [what its tests rely on](scenarios.md#what-a-test-relies-on) | warning | warning | yes |
| `require_execution_evidence`: [evidence](rust.md#execution-evidence) that a test ran its code. Only for tests in Rust | – | – | – |
| `require_review_on_joint_change`: a current review of a test that [changed together with its code](joint-changes.md). *Since 0.9.0* | – | – | – |
| `require_exemption_reason`: a reason in each exemption | warning | yes | yes |

Without a setting, the policy is `basic`. It passes what the gate passed before there were policies, and can add warnings.
The exception is a requirement that was removed without a record, which fails with the profile `ci`.

Each rule counts for each requirement. A `scenarios.md` with scenarios for other requirements is not enough, and neither is a scenario
that does not apply.

## Single rules

A rule that is named counts instead of the one of the level. It is `true`, `false`, or `"warning"`, which shows what is missing and does not
change the verdict:

```toml
[policy]
level = "standard"
require_edges = "warning"
```

A profile can only demand more than the tables shared by both. specknit refuses one that demands less, exit code `2`, because a weaker profile
would be a way around the policy. `specknit check` shows each rule and the setting that it comes from.

## Exemptions

Some requirements cannot have a test. Name the requirement, the check and the reason:

```toml
[[policy.exemptions]]
requirement = "req:help/fr-003"
check = "tests"
reason = "Static informational content"
```

- `check` is `tests`, `scenarios`, `edges`, `review`, `dependencies` or `execution`.
- With a revision, such as `req:help/fr-003#2`, the exemption ends with the next one.
- It covers only what is **absent**. A failed test, an open scenario or an outdated review is still a defect.
- The gate lists the exemptions that it used. One that is not needed, or for a requirement that does not exist, is a defect.

## Findings

The codes in `--json` are `policy.tests`, `policy.scenarios`, `policy.edges`, `policy.review`, `policy.dependencies` and `policy.execution`, and
for exemptions `policy.exemption_unknown`, `policy.exemption_unnecessary` and `policy.exemption_without_reason`. Defects are in `findings`, and
what a rule only warns about is in `warnings`, next to reports that do not say [which files were
tested](test-results.md#the-files-that-were-tested).

The codes of `require_review_on_joint_change` begin with `joint.` and are listed with [Joint changes](joint-changes.md). It has no exemptions: a recorded
review is the way out.

## Older settings

`gate.require_scenarios` and `gate.require_edges` demand the document for each feature, not something for each requirement.
`scenarios.require_current_review` also decides what `specknit scenarios` accepts. They keep working next to a policy. `false` for one of them is refused if the
policy demands the same check.
