# Weaker checks

Whoever has to make a check pass can also change what is checked. `specknit policy diff` lists what a change does to the checks themselves:

```sh
specknit policy diff --base origin/main
```

```text
POLICY WEAKENED
  - gate.require_scenarios: true → false  specknit.toml
  - scenarios.require_current_review: true → false  specknit.toml
  - verify.reports: the source `e2e` was removed  specknit.toml
  - verify.reports: the source `web-e2e`: the project `phone` was removed  specknit.toml
```

*Since 0.4.0.*

It compares the **effective** settings of both profiles with those of the merge base. A value that only moved to another table is no change.

- **Weakened**: a rule demands less, a report, a project or a protected path is gone, an exemption or an ignore pattern is new, a scenario or an
  edge case is gone or no longer applies. A source of test results has another `results`, `root` or `runner`, or the evidence another path
  (since 0.5.0): from then on, another file counts as the proof. Another order of ignore patterns counts as well if one of them starts with `!`, because the last one that
  fits a file decides. `[adoption]` is gone or has the mode `new` instead of `new-and-changed`, or
  `.specify/adoption.json` excuses a gap that it did not excuse before, see [An existing project](../guides/existing-project.md).
- **Weakened** by a rule of `approvals` (since 0.5.0): a protected path has one more signer, also if that comes from a new rule with a narrower or a wider
  pattern. A new rule for paths that nobody protected is stricter.
- **Weakened** by `bindings.toml` (since 0.5.0): a file is bound to a requirement no more, so a change of it does not select the requirement.
- **Weakened** in `[coordination]` (since 0.9.0): a path needs no [review](../guides/review-of-a-change.md) or no person any more, has one more reviewer, or a name is no agent any more.
- **Strengthened**: the other way round.
- **Changed**: nobody can order the two sides without looking. That is every other setting, a new review, a confirmed editorial change, and
  files that specknit does not understand: workflows, and the configuration of Playwright, Vitest, Vite, Jest and nextest. For these it says only that they changed.

The command shows and does not judge, so its exit code is `0`. `--json` has a stable `code` for each kind of change.

## Demand an approval

With the rule `require_approved_policy` of the [policy](../verification/policies.md), each weakening is a defect of the gate. `strict` has it, and `standard` warns:

```toml
[policy]
level = "standard"
require_approved_policy = true
```

```sh
specknit --profile ci gate --trusted-base "refs/remotes/origin/$GITHUB_BASE_REF"
```

Without a trusted base, the gate cannot know that. It fails with `--profile ci`, and warns on your computer.

The rule counts if the trusted base or the change has it, so a change cannot switch it off. A weakening is accepted when the base protects its
file with [approvals](approvals.md) and an allowed person has signed the present content. Protect at least `specknit.toml`, and
`specs/*/scenarios.md`, `specs/*/edges.md`, `specs/*/bindings.toml` and `.specify/adoption.json`, if you have them. For a file that is not protected or that was
deleted, there is nothing to sign: a maintainer looks at it and merges past the check.

## What stays unprotected

- **Who wrote a report.** A report that Git tracks is [refused](../verification/test-results.md#reports-in-git), but a job that can write files
  can write a report as well.
- **What a requirement says** is no setting. `specknit review` and [`specknit revision check`](../guides/revisions.md) show how it changed. To remove
  a requirement needs [a record](../guides/history.md#the-gate-demands-a-record).
- **Files that specknit does not understand.** A smaller test matrix in `playwright.config.ts` is only listed. `projects` and `shards` in
  `verify.reports` make sure that the results are complete, whatever the runner was told.
- **The workflow** that calls specknit, and the settings of GitHub or GitLab. Require a review of `.github/workflows/`.
- **Files outside of the root of the project.**

[SECURITY.md](../../SECURITY.md#trust-model) names the kinds of trust behind a verdict.
