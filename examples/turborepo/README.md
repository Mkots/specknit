# specknit in a pnpm workspace with Turborepo

One specknit project for the whole repository: `.specify/`, `specs/` and `specknit.toml` are in the root, and the
packages have none of them.

| Directory | Holds |
|---|---|
| `specs/001-greeting/` | The requirements of the greeting |
| `specs/002-escaping/` | A second feature, which relies on the first |
| `apps/web/` | An app. Implements the greeting's FR-001 and the escaping, with two suites of Vitest: `test:unit`, and `test:contract` for the page |
| `packages/greeting/` | A shared package. Implements the greeting's FR-002, with the suite `test:unit` |
| `e2e/` | A Playwright test, `test:e2e`, against the built app, in Google Chrome for desktop and phone |

## Features and requirements

The specs, the code and the tests are linked by the IDs. The tags are comments.

| Requirement | Says | Code | Tests |
|---|---|---|---|
| [`req:greeting/fr-001#1`](specs/001-greeting/spec.md) | Greet by name | `impl:` in [`apps/web/src/index.ts`](apps/web/src/index.ts) | [`packages/greeting`](packages/greeting/src/index.test.ts), [`apps/web`](apps/web/src/index.test.ts) |
| [`req:greeting/fr-002#1`](specs/001-greeting/spec.md) | Greet the world without a name | `impl:` in [`packages/greeting/src/index.ts`](packages/greeting/src/index.ts) | [`packages/greeting`](packages/greeting/src/index.test.ts), [`e2e`](e2e/tests/greeting.spec.ts) |
| [`req:escaping/fr-001#1`](specs/002-escaping/spec.md) | Show markup in a name as text | `impl:` in [`apps/web/src/index.ts`](apps/web/src/index.ts) | [`apps/web`](apps/web/src/index.test.ts) |

The dependency between the features is this line in [`specs/002-escaping/spec.md`](specs/002-escaping/spec.md):

```text
Needs: impl, test, req:greeting/fr-001#*
```

## Explore the links

These need `specknit` only:

```sh
specknit trace                                  # is every requirement covered?
specknit query greeting/fr-001 --downstream     # the requirement, its code and tests, and what relies on it
specknit query --file apps/web/src/index.ts     # the requirements behind a file
specknit impact --requirement greeting/fr-001   # what a change can affect, and the tests to review
specknit matrix                                 # all requirements in one table
```

`trace` ends with `ok`. `impact` names `req:escaping/fr-001` as affected, and its test as one to review.

To see stale code being caught, change `req:greeting/fr-001#1` to `#2` in
[`specs/001-greeting/spec.md`](specs/001-greeting/spec.md) and run `specknit trace` again. It exits `1`: the code and
tests are still tagged `#1`. `git restore specs` undoes it.

## Run the tests

You need Node.js 22.18 or newer, pnpm and `specknit`.

```sh
pnpm install
pnpm --filter @example/e2e exec playwright install chrome
pnpm test
specknit gate
```

`gate` ends with `PASS`: everything is linked, and all tests passed. `specknit verify` shows the result of each test.

`lint`, `trace`, `verify`, `gate` and `check` do the same in every directory of the repository. Only the paths in the output of
`trace` and `verify` start at the directory you are in:

```sh
cd apps/web
specknit trace --feature greeting
specknit verify
```

`specknit check` reports missing templates and skills. `specknit init` in the root adds them; the example does without.

While you change something, ask what it touches. Both commands need a commit to compare with:

```sh
specknit review --base main   # requirements that changed, and the code and tests linked to them
specknit tests --base main    # the packages to test, the commands, and what is still open
```

Then run only the tests that the change needs, and check only the requirements that it affects:

```sh
node scripts/test-affected.mjs main   # the plan of `specknit tests`, carried out
specknit gate --base main
```

If you changed code together with its test, let the old test judge the new code. This needs specknit 0.10.0, and everything in a commit:

```sh
node scripts/replay.mjs main pnpm exec turbo run test:unit   # runs in checkouts of its own
```

A requirement can have tests in several packages. `specknit tests` finds them by the links, and `turbo run test --affected`
only by the dependencies between packages.

A requirement needs several tests here. FR-001 names the test in the app explicitly, because an ID can be used only once:
`Needs: impl, test, test:greeting/fr-001-page`.

## Rules for the setup

- **Each configuration of a runner has a reporter with its own `sourceId`**, here `web`, `web-contract`, `greeting` and `e2e`. The reporters
  write to `.specknit/results/` in the root. The root `specknit.toml` lists the sources, so that a missing one is noticed.
- **Ignore what is generated**, see `.gitignore`. specknit and flashtrace skip ignored files. Playwright copies test code
  into `test-results/`, so its tags would count twice. `specknit check` names such directories.
- **Name the task of each report** if a package has several suites, with `task` in `specknit.toml`. There is no task `test` here, and
  none is needed. `pnpm test` in the root starts the named ones.
- **Do not cache the tests**: `turbo.json` has `"cache": false`. A report from Turborepo's cache has the time of the original
  run, and specknit refuses results that are older than the sources.
- **Let the ID of the run through.** Turborepo hides environment variables from the tasks unless `passThroughEnv` names them.
- **Do not make `specknit` a Turborepo task.** On a cache hit, the outputs and the summary for GitHub Actions would be
  missing.
- **Run the tests of all packages.** With `--filter` or `--affected`, reports can be missing or outdated, and
  then `specknit verify` and `specknit gate`, which look at the whole repository, do not pass. For a part, take the packages from
  `specknit tests` and check it with `specknit gate --base`.
- **Give each entry of `[[verify.reports]]` its `root`.** That is how the gate knows which package a missing report is about.
- **Use `--continue`**, so that a failed package does not keep the others from writing their reports.

## In CI

[`.github/workflows/verify.yml`](.github/workflows/verify.yml) has two ways:

| Run | Tests | Verdict |
|---|---|---|
| Pull request | one job for each suite that `specknit tests --base` plans | `specknit gate --base` |
| `main`, and each working day | all | `specknit gate` |

The jobs of a pull request use these scripts. They only hand on what specknit says:

| Job | Script | What it does |
|---|---|---|
| `plan` | [`scripts/plan.mjs`](scripts/plan.mjs) | Turns the plan into a matrix. Fails if it is not known how to run the tests |
| `test` | [`scripts/run-unit.mjs`](scripts/run-unit.mjs) | Starts the command of one unit, without a shell |
| `gate` | [`scripts/jobs-passed.mjs`](scripts/jobs-passed.mjs) | Fails after the gate if a job failed, or was skipped although the plan has units |

- **This needs specknit 0.7.0** or newer, in the workflow and on your computer. Older versions do not know `task` in `specknit.toml`.
- Require the job `gate` in the settings of the branch. It has the only verdict.
- All jobs check out the same merge commit, and `HEAD^1` is the base in each of them. The jobs `plan` and `gate` need `fetch-depth: 0` for it.
- The gate also runs after a failed test, so it shows both.
- If the change has no bounds, for example because the lock file changed, each suite gets a job, and the plan and the gate say why.
- Keep the full run. It finds what no source says, such as a test that needs another package without a dependency on it.
- The Playwright projects use Google Chrome Stable, `channel: "chrome"`. A project whose tests did not run is missing in the report, and the gate does not pass.

[CI](https://mkots.github.io/specknit/docs/integrations/ci/#one-job-for-each-suite) explains the plan and has measurements.
