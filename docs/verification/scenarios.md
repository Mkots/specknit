# Scenarios

One requirement can have several outcomes. `specknit scenarios setup` creates `scenarios.md` in the feature, a table with
the kinds that are easy to forget: success, empty, loading, validation, authorization, keyboard, mobile. You decide what
applies, and name the tests by their IDs without a revision:

```markdown
| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|---|---|---|---|---|---|---|---|
| The payment is accepted | success | yes | FR-001 | contracts/pay.md | test:checkout/fr-001-page | desktop, phone | yes, Ada |
| The card is declined | validation | yes | FR-002 | contracts/pay.md | test:checkout/fr-002-page | | no |
```

`specknit scenarios` puts the code and the test results next to each outcome. It is open if a test or its result is
missing, did not pass or is outdated, or if one of the `Projects` of Vitest or Playwright has no result. Results in other projects
do not count. If `Projects` is empty, the tests have to pass where they ran, and
[where the settings demand it](test-results.md#every-project-of-a-runner). It is unclear if the requirement does not list the test under `Needs:`, or if
one test stands for two outcomes. The exit code is `1` until every outcome that applies has passed.

A passed test does not prove that it checks the outcome. That is what **Reviewed** is for: a person sets it, and the
output shows both.

## Reviews of scenarios

A "yes" in the column stays there when somebody weakens the assertion later. A recorded review does not: it is bound to what
you read.

```sh
specknit scenarios approve --feature checkout --scenario "The payment is accepted"
```

This shows the outcome, the requirement with its revision and text, and the source of the linked tests, and asks on the
terminal whether the tests check the outcome. After a `yes` it writes `reviews.json` next to `scenarios.md`. Commit the
file. `--preview` only shows the same. There is no option that skips the question, and agents must not answer it.

`specknit scenarios` then has a state for each outcome, apart from the test results:

| Review | Meaning |
|---|---|
| `current` | Nothing changed since the review |
| `stale` | Something changed. Each change is named with its place |
| `missing` | Nobody recorded a review |
| `unverifiable` | It cannot be compared, for the reason that is given |

```text
? The payment is accepted (success): unclear, review stale
    test         test:checkout/fr-001-page  e2e/checkout.spec.ts:2  passed
    • test:checkout/fr-001-page also stands for "The receipt is shown"; review that it checks both
    • review: the source of test:checkout/fr-001-page changed  e2e/checkout.spec.ts:3
```

**Renew a stale review.** Look at what changed since the review was recorded, then run the same command again. Only that
makes the review current, passing tests do not:

```sh
git log -1 --format=%h -- specs/001-checkout/reviews.json     # the commit of the last review, such as 1a2b3c4
git diff 1a2b3c4 -- e2e/checkout.spec.ts specs/001-checkout/
specknit scenarios approve --feature checkout --scenario "The payment is accepted"
```

If the file has several reviews, `git log -p` on it shows which commit has yours.

**What counts.** The ID, revision, title and text of the requirement; the name, kind, `Applies`, contract and projects of the
scenario; the content of the contract; for each linked test its ID, file, name and source; and [what the test relies
on](#what-a-test-relies-on), such as helpers, hooks and fixtures. White space in a text does not count, nor do white space and
comments in code. Other tests in the file, line numbers, the order of the table and the column Reviewed do not count either.

**When it is not certain.** The review is `unverifiable` if the source of a test cannot be isolated, for example because
`test.each` or a macro makes the test, the function is declared elsewhere, or no runner in `specknit.toml` knows the file. The same
is true if an import on the way cannot be resolved. Such a scenario cannot be approved either.

**Older reviews.** A `reviews.json` with version 1 does not say what the tests relied on. Its reviews are `unverifiable`, also if nothing changed. Nobody can
fill that in afterwards. Look at each one again with `specknit scenarios approve`, whose preview now lists the inputs.

With version 2, specknit compared whole files of Rust modules. These reviews stay valid as long as the files are the same. After a change in one of
them, also an unrelated one, renew the review once. From then on only the items that the test uses count. specknit 0.9 and older refuse a
`reviews.json` with version 3, so update everybody first.

**Names and IDs.** A scenario is found by its exact name. If a name repeats, or if you want to be able to change it, add a
column `ID` with a value such as `S001` for each line and use that for `--scenario`. When a scenario without an ID gets a new
name, its review is listed as one without a scenario, and the next review of the feature drops it.

**Rely on it.** One test for two outcomes makes both unclear until somebody reviewed them. By default, a "yes" under Reviewed is
enough for that. To accept only a current review, set this in `specknit.toml`:

```toml
[scenarios]
require_current_review = true
```

An existing project can record reviews first and turn this on when `specknit scenarios` shows no missing ones. A "yes" stays
visible as a note, but it is never turned into a review: nobody knows which tests it was about. The state of a review does
not change the exit code by itself.

**Who made it.** `reviews.json` says what was reviewed, not by whom. Whoever can change the file can claim a review. If that
matters, protect it with [approvals](../security/approvals.md), for example with `paths = ["specs/*/reviews.json"]`. A review then counts
once the file is signed with `specknit approve`.

## An example with two pull requests

The gate of specknit has reviews of its own 23 scenarios. Two pull requests show what they add. The tests are green in both.

| | Change | Tests | Reviews | `specknit gate` |
|---|---|---|---|---|
| [242](https://github.com/Mkots/specknit/pull/242) | Records the reviews | passed | 23 current | `PASS` |
| [243](https://github.com/Mkots/specknit/pull/243) | Weakens one assertion | passed | 22 current, 1 stale | `FAIL` |

The second one changes a line of a test whose scenario says that a new run of the tests renews no review:

```diff
-    assert_eq!(codes(&report), ["review.stale"]);
+    assert!(!codes(&report).is_empty());
```

The test would now accept any finding there, and it still passes. Without a review, the gate would pass. With one, the gate names the scenario
as `review.stale`, the only defect in the whole project, and gives the reason: "the source of test:gate/fr-010-new-run changed". A
person then decides whether the weaker test still checks the outcome.

**What it costs.** One person read and confirmed the 23 scenarios in 13 minutes. Helpers count as well, so a change of a helper
that many tests use makes many reviews stale at once, see [what a test relies on](#what-a-test-relies-on).

## What a test relies on

A test can stay the same to the byte and lose its assertion, because it was in a helper. So specknit follows the source from the test,
without running it:

| Tests | Followed |
|---|---|
| Vitest, Playwright | The helpers, constants and hooks that the test uses or that run around it, through imports, re-exports, aliases of `tsconfig.json`, `package.json` and Vite, and packages of the workspace. Fixtures, mocks and `__mocks__`, snapshots, files that a string names unless Git ignores them, and the configuration of the runner with its setup files |
| Rust | The items that the test names, and those that they name, in its file and in other modules, also in other crates of the project. Implementations of the types and traits among them, and macros. Files in `include_str!` and the like |

- **The code under test does not count.** That is each file with a tag for an implementation, together with what it imports. A review is about
  the tests, and the results of the tests are about the code.
- **Single declarations** are compared where they can be told apart. A change of another helper in the same file does not matter.
- **Whole files of Rust modules** count where a macro can hide something: if the file calls a macro outside of a function, such as `thread_local!`, or
  has an attribute or a derive that specknit does not know. An `impl` always counts as a whole, so a new method of a shared type matters.
- **Packages from a registry** count by their name only.

A stale review names the input and the way to it, for example `test/pay.test.ts → test/expect.ts`.

**What the source does not say.** An import with a computed name makes the review `unverifiable`. Other things leave no trace: a path that
is computed for reading a file, any file that a Rust test reads at run time, a module that is loaded only for its effect, and matchers that a
plugin adds. Declare them, and `of` names the files that rely on them:

```toml
[[scenarios.inputs]]
of = ["test/plugins.ts"]
paths = ["test/plugins/*.ts"]
```

Files that are added, changed or removed under `paths` then count. The gate uses the same inputs to find out which results are too old
and [what a change affects](gate.md#only-what-a-change-affects).
