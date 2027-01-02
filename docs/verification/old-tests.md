# Old tests on new code

If code and its test [changed together](joint-changes.md) while the requirement stayed the same, the old test can tell whether the behaviour changed: run it on the new code.
specknit says what to run and what the results mean, and your CI runs the tests.

*Since 0.10.0.*

```sh
specknit replay plan --base origin/main
# run the tests, see below
specknit replay evaluate --base origin/main --results .specknit/replay
```

```text
Needs attention
  req:shop/fr-001#1  test:shop/fr-001#1
      web/shop.test.ts: the old test fails on the new code, and the requirement is the same
      from the base: web/shop.test.ts

Either the behaviour changed, or the old test does not fit the new code. Somebody has to look.
```

This is information. It changes no exit code, and [`specknit gate`](gate.md) does not know it. Both commands start no test and change no file.

## Three runs

| Directory of the reports | Tests | Code | Why |
|---|---|---|---|
| `old-old` | old | old | A test that failed before proves nothing |
| `new-new` | new | new | The change has to work by its own measure |
| `old-new` | old | new | The question |

"Old" is the merge base with the revision, and "new" is `HEAD`, so everything has to be in a commit. For the third run, take the new commit and bring back the files that the plan
names in `restore`: the test, and its helpers, fixtures and snapshots that changed. `specknit replay plan --json` has:

| Field | Meaning |
|---|---|
| `version` | `1`. It is raised when a field changes its meaning |
| `state` | `ready`, or `nothing` if there is no test to run |
| `base`, `head` | The two commits |
| `pairs` | Each requirement with its test, and the files that this test needs |
| `tests` | The files with these tests |
| `restore` | The files to bring back, each with the ID that Git gives to its content |
| `left_out` | Pairs that are inconclusive without a run, with the reason |

It names tests and no commands. In a monorepo, [`specknit tests --json`](focused-test-runs.md) knows the commands.

## What the results mean

| Old on old, new on new, old on new | `result` | |
|---|---|---|
| pass, pass, fail | `needs_attention` | The behaviour changed, or the old test does not fit the new code |
| pass, pass, fail, and the requirement has a new revision with another text | `new_revision` | The test had to change |
| pass, pass, pass | `no_difference` | This does not prove that both tests check the same |
| anything else | `inconclusive` | A control that failed, a test that was skipped or passed only when it was repeated, a file that could not be loaded |

Each requirement of a test has an answer of its own. If the test covers two and only one was withdrawn, a failure still counts for the other.

The plan leaves a pair out if a run would say nothing, for example because

- the test moved to another file, lost its tag, or is not run by Vitest. Playwright, Rust and others are not supported yet;
- the old test imports a name that the new code does not have any more, as after a rename;
- a file belongs to the test and to the code, so that neither version of it fits.

**What it cannot see**: a file that the test imports and nothing links to the code counts as a helper, and is brought back. Tag the code, or [bind](gate.md#files-that-no-tag-reaches)
its file. Installed packages and the settings of the runner are the new ones, unless the test relies on them. A test that fails now and then can look like a changed behaviour: with
`retry` in the settings of Vitest it is inconclusive instead.

## Reports that are refused

The reports are those of [`@mkots/specknit-vitest`](vitest-and-playwright.md). Each says which commit it tested and which files differed from it, so specknit knows which version of a helper was used.
`evaluate` makes the plan again and ends with exit code `2` if

- one of the three directories is missing or has no report,
- a run did not come to its end, or a shard is missing,
- a run tested another commit, or other contents of files than the plan says.

A report is only read. Nothing in it is executed.

## In CI

[`scripts/replay.mjs`](../../examples/turborepo/scripts/replay.mjs) of the example does all of it: it makes three checkouts with `git worktree`, outside of yours, and runs a command in
each. Copy it, and add a job:

```yaml
  old-tests:
    if: github.event_name == 'pull_request'
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
        with:
          fetch-depth: 0
          persist-credentials: false
      - uses: actions/setup-node@v7
        with:
          node-version: 24
      - run: corepack enable
      - run: npm install --global specknit
      - run: node scripts/replay.mjs HEAD^1 pnpm test:unit
```

The summary of the run has the answer. The job runs code of the pull request, so give it no secrets.

## What it costs

- **Nothing but the plan** if no code changed together with its test.
- **Otherwise up to three installations and three runs** of the command. In the [example](../../examples/turborepo), with one small suite and all packages in the store of pnpm, this took
  6 to 8 seconds altogether. With a slow suite, let the command run only the files that the script names in `REPLAY_TESTS`.
- **Two of the runs can exist already.** The usual run of the pull request is new on new, and the last one of the main branch can be old on old. Put their reports into `.specknit/replay/new-new` and
  `old-old` before you start the script, and it leaves these runs out. If they are about other commits, they are refused.
