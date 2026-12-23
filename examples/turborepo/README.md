# specknit in a pnpm workspace with Turborepo

One specknit project for the whole repository: `.specify/`, `specs/` and `specknit.toml` are in the root, and the
packages have none of them.

| Directory | Holds |
|---|---|
| `specs/001-greeting/` | The requirements |
| `apps/web/` | An app. Implements FR-001, with Vitest tests |
| `packages/greeting/` | A shared package. Implements FR-002, with Vitest tests of the same names |
| `e2e/` | A Playwright test that runs in two browser configurations |

## Try it

You need Node.js 22.18 or newer, pnpm and `specknit`.

```sh
pnpm install
pnpm --filter @example/e2e exec playwright install chromium
pnpm exec turbo run test --continue --force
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

- **Each package writes its own report**, here `reports/vitest.json` or `reports/playwright.json`. The root
  `specknit.toml` lists them all.
- **Ignore what is generated**, see `.gitignore`. specknit and flashtrace skip ignored files. Playwright copies test code
  into `test-results/`, so its tags would count twice. `specknit check` names such directories.
- **Run the tests with `--force`** before `specknit verify`. A report from Turborepo's cache has the time of the original
  run, and specknit refuses results that are older than the sources.
- **Do not make `specknit` a Turborepo task.** On a cache hit, the outputs and the summary for GitHub Actions would be
  missing.
- **Run the tests of all packages.** With `--filter` or `--affected`, reports can be missing or outdated, and
  then `specknit verify`, which looks at the whole repository, does not pass. For a quick check in between, use the
  commands that `specknit tests` suggests.
- **Use `--continue`**, so that a failed package does not keep the others from writing their reports.

[`.github/workflows/verify.yml`](.github/workflows/verify.yml) shows the steps in CI. `specknit verify` also runs after a
failed test, so the job shows both.
