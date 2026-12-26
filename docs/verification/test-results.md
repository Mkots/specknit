# Test results

`specknit verify` combines the trace with the results of test runs. It reads the reports that the runners write and
starts no tests itself.

- A requirement counts only if the test at its tag passed. A failed, skipped or missing test is a defect. A test that
  passed after a retry counts, but is named. A test that is declared to fail, such as `test.fails`, verifies nothing.
- A tag belongs to the test that follows it. If several tests check one requirement, put them into a module or suite and
  place the tag in front of it: then all of them have to pass.
- Results of a run that tested [another content](#the-files-that-were-tested) of a source file are refused. Files that
  `.gitignore` or `.ignore` hides, such as fixtures, are not compared. If a source file cannot be read, there is no verdict but an
  error.
- Only `test` tags are checked, and tagged tests in languages without a runner are reported as not supported.

| Runner | Tests | Report |
|---|---|---|
| `nextest` (default in a Cargo project) | Rust | JUnit, by default `target/nextest/default/junit.xml` |
| `specknit` | JavaScript and TypeScript, with Vitest or Playwright | [Its own format](../../schemas/README.md), by default in `.specknit/results/`, from the [reporters](vitest-and-playwright.md) |

Without options and [settings](../reference/configuration.md), `specknit verify` takes the default reports that exist. If there are both, name
them in the settings.

## The files that were tested

*Since 0.4.0.*

A run records which files it tests: the commit, and the content of each file that differs from it. The reporters do so by
themselves, and [nextest](rust.md) with `specknit fingerprint`. The results then count as long as the files have this content,
whatever their times are, and also in another checkout.

Without this record, a file that is newer than the results makes them outdated, and a warning says that only times were compared. A
file can be changed and keep its time, so ask for the record in CI:

```toml
[profiles.ci.verify]
require_fingerprint = true
```

## Flaky tests

*Since 0.4.0.*

A test that passed only when it was repeated counts, and every report names it. `verify.retries` can be stricter:

```toml
[profiles.ci.verify.retries]
policy = "threshold"
max_flaky_percent = 2
```

- `allow` is the default.
- With `fail`, such a test verifies nothing, so its requirement is a defect. So is a test whose report does not tell its attempts.
- `threshold` limits the share of flaky tests among all tests that ran, whether they have a tag or not.

## Several reports

specknit reads all reports in `.specknit/results/`, so several packages and runners need no settings. The runners write there from
any directory, and the reporters keep the directory out of Git.

What nobody expects is not missed, though: a job that did not run leaves no report. List the sources in
[`specknit.toml`](../reference/configuration.md), and there is no verdict without them:

```toml
[[verify.reports]]
runner = "specknit"
source = "cart-unit"

[[verify.reports]]
runner = "specknit"
source = "web-e2e"
projects = ["desktop", "phone"]  # each needs a test
shards = 3

[[verify.reports]]
runner = "nextest"
```

`results` names another file or directory, and `root` the workspace that a report is about, by default the root of the project. A
tag is checked against the reports that have its file, so equal names in different packages do not mix.

For jobs and shards, see [CI](../integrations/ci.md#jobs-and-shards).
