# CI

A workflow runs your tests, and then asks specknit for the verdict:

```yaml
- run: specknit --profile ci lint
- run: npm test
- run: specknit --profile ci gate
  if: ${{ !cancelled() }}
```

[`gate`](../verification/gate.md) includes what `trace` and `verify` say. With `!cancelled()`, a failed test does not keep the report
from being evaluated, and the job stays failed. The [profile](../reference/configuration.md#profiles) `ci` can be stricter than the one
on your computer.

## Pull requests

In a pnpm workspace, evaluate [only what the change affects](../verification/gate.md#only-what-a-change-affects). In every
project, look for [new files without a requirement](../guides/files-without-a-requirement.md):

```yaml
- run: specknit --profile ci gate --base "origin/$GITHUB_BASE_REF"
- run: specknit --profile ci untraced --base "origin/$GITHUB_BASE_REF"
```

On other pushes, the full gate looks for [changed texts](../guides/revisions.md) and [removed requirements](../guides/history.md#the-gate-demands-a-record) only if it knows what to compare with. The
policies `standard` and `strict` demand that, and `strict` also asks whether [the checks became weaker](../security/weaker-checks.md):

```yaml
- run: specknit --profile ci gate --revision-base HEAD^1 --trusted-base HEAD^1
```

All of these options need the history, so set `fetch-depth: 0` for `actions/checkout`. Run all tests and the full gate on `main`, on a
schedule and before a release. The [example](../../examples/turborepo/.github/workflows/verify.yml) has a workflow with both.

If your team [claims tasks](../guides/claims.md#in-ci), `specknit claim check --base main --commits` tells whether a change stays in the claims of its authors.

If `coordination.reviews` demands [a signed review by somebody else](../guides/review-of-a-change.md#in-the-gate), the job of the gate needs `--trusted-base`, the whole history and `ssh-keygen`.

To check signatures in a pull request, see [Approvals](../security/approvals.md).

## One job for each suite

*Since 0.7.0.*

In a pnpm workspace, `specknit tests --base` has [a plan for CI](../verification/focused-test-runs.md#a-plan-for-ci) with a unit for each suite that a pull request needs. The
[example](../../examples/turborepo/.github/workflows/verify.yml) makes a matrix of it:

| Job | What it does |
|---|---|
| `plan` | Compares with `HEAD^1`, the base of the pull request, and hands on `units`. It fails if the state is `unresolved` |
| `test` | One for each unit, in parallel, with `fail-fast: false`. Uploads `.specknit/results/` under a name with the `id`, also after a failure |
| `gate` | Collects the artifacts, and runs `specknit gate --base HEAD^1` in the same commit. Require this one |
| `full` | On `main` and on a schedule: all tests, and `specknit gate` without `--base` |

- **An empty matrix is an error** of GitHub Actions, so `test` has the condition `needs.plan.outputs.units != '[]'`. The last step of `gate` accepts a skipped `test` only if the plan was made and has no units.
- **The gate takes the base from the checkout, not from the plan.** `HEAD^1` is the same in all jobs, while a branch can move on between them.
- **Set `require_fingerprint`** for the profile `ci`. Then each report has to be about the files that the gate sees.
- **Pass a unit as a variable** of the environment, and never write `${{ }}` with its fields into a script. Names in a pull request are not to be trusted.
- **Tests without a tag** can fail without a word from the gate, so the job also looks at the result of `test`.

What it saves depends on the suites. These are the times of the small example on one computer, where each job has a clean checkout and an installation of its own:

| Change | Scope | Suites | Until the verdict, in parallel | All jobs together | Everything in one job |
|---|---|---|---|---|---|
| One requirement | `affected` | 2 of 4 | 4.1 s | 6.4 s | 5.4 s |
| The package that all others use | `affected` | 4 of 4 | 6.8 s | 13.6 s | 4.9 s |
| The lock file | `full` | 4 of 4 | 5.9 s | 12.2 s | 4.8 s |
| A document | `no_impact` | 0 of 4 | 1.5 s | 1.5 s | 4.6 s |

The plan itself takes 0.9 s of it. With tests of a second each, one job for everything is as good. Separate jobs pay off when a suite takes longer than the start of a job. CI repeats the measurement with
[`scripts/ci/example-jobs.mjs`](https://github.com/Mkots/specknit/blob/main/scripts/ci/example-jobs.mjs), which also checks that both ways have the same result for the affected requirements.

## Jobs and shards

Each shard writes a file of its own. Bring them together in a last job, which has to check out the same commit:

```yaml
jobs:
  e2e:
    strategy:
      fail-fast: false
      matrix:
        shard: [1, 2, 3]
    steps:
      # checkout and installation
      - run: npx playwright test --shard=${{ matrix.shard }}/3
      - uses: actions/upload-artifact@v7
        if: ${{ !cancelled() }}
        with:
          name: specknit-${{ matrix.shard }}
          path: .specknit/results/
          include-hidden-files: true
  verify:
    needs: e2e
    if: ${{ !cancelled() }}
    steps:
      # checkout and installation of specknit
      - uses: actions/download-artifact@v8
        with:
          pattern: specknit-*
          merge-multiple: true
          path: .specknit/results/
      - run: specknit --profile ci verify
```

- A missing shard, two different reports for the same part, and reports of different runs are errors. The ID of the run comes from
  GitHub Actions or GitLab CI. Elsewhere, set `SPECKNIT_RUN_ID` to the same value in all jobs, and to another
  one for each run.
- Reports in another job count if the checkout has [the content that was tested](../verification/test-results.md#the-files-that-were-tested).
  Ignore what the build generates. For nextest, bring `.specknit/runs/` along with the JUnit file.
- Keep the raw reports of all shards. A report that Playwright merged does not say what ran.
- Do not cache reports, such as those of a Turborepo task: a restored report is as old as its run.

*Since 0.4.0.*

Shards of different commits are errors, too, and so is a shard that ran with local changes next to one without.
