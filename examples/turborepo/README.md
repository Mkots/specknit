# specknit in a pnpm workspace with Turborepo

One specknit project for the whole repository: `.specify/`, `specs/` and `specknit.toml` are in the root, and the
packages have none of them.

| Directory | Holds |
|---|---|
| `specs/001-greeting/` | The requirements of the greeting |
| `specs/002-escaping/` | A second feature, which relies on the first |
| `apps/web/` | An app. Implements the greeting's FR-001 and the escaping, with Vitest tests |
| `packages/greeting/` | A shared package. Implements the greeting's FR-002, with Vitest tests of the same names |
| `e2e/` | A Playwright test that runs in two browser configurations |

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
pnpm --filter @example/e2e exec playwright install chromium
pnpm exec turbo run test --continue
specknit verify
```

`lint`, `trace`, `verify` and `check` do the same in every directory of the repository. Only the paths in the output of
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

A requirement needs several tests here. FR-001 names the test in the app explicitly, because an ID can be used only once:
`Needs: impl, test, test:greeting/fr-001-page`.

## Rules for the setup

- **Each configuration of a runner has a reporter with its own `sourceId`**, here `web`, `greeting` and `e2e`. The reporters
  write to `.specknit/results/` in the root. The root `specknit.toml` lists the sources, so that a missing one is noticed.
- **Ignore what is generated**, see `.gitignore`. specknit and flashtrace skip ignored files. Playwright copies test code
  into `test-results/`, so its tags would count twice. `specknit check` names such directories.
- **Do not cache the tests**: `turbo.json` has `"cache": false`. A report from Turborepo's cache has the time of the original
  run, and specknit refuses results that are older than the sources.
- **Let the ID of the run through.** Turborepo hides environment variables from the tasks unless `passThroughEnv` names them.
- **Do not make `specknit` a Turborepo task.** On a cache hit, the outputs and the summary for GitHub Actions would be
  missing.
- **Run the tests of all packages.** With `--filter` or `--affected`, reports can be missing or outdated, and
  then `specknit verify`, which looks at the whole repository, does not pass. For a quick check in between, use the
  commands that `specknit tests` suggests.
- **Use `--continue`**, so that a failed package does not keep the others from writing their reports.

[`.github/workflows/verify.yml`](.github/workflows/verify.yml) shows the steps in CI. `specknit verify` also runs after a
failed test, so the job shows both.
