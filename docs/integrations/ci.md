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

To check signatures in a pull request, see [Approvals](../security/approvals.md).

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
