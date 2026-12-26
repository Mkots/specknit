# Test results

`specknit verify` combines the trace with the results of test runs. It reads the reports that the runners write and
starts no tests itself.

- A requirement counts only if the test at its tag passed. A failed, skipped or missing test is a defect. A test that
  passed after a retry counts, but is named. A test that is declared to fail, such as `test.fails`, verifies nothing.
- A tag belongs to the test that follows it. If several tests check one requirement, put them into a module or suite and
  place the tag in front of it: then all of them have to pass.
- Results that are older than a source file are refused. Files that `.gitignore` or `.ignore` hides, such as fixtures,
  are not compared. If the age of a source file cannot be determined, there is no verdict but an error.
- Only `test` tags are checked, and tagged tests in languages without a runner are reported as not supported.

| Runner | Tests | Report |
|---|---|---|
| `nextest` (default in a Cargo project) | Rust | JUnit, by default `target/nextest/default/junit.xml` |
| `specknit` | JavaScript and TypeScript, with Vitest or Playwright | [Its own format](../../schemas/README.md), by default in `.specknit/results/`, from the [reporters](vitest-and-playwright.md) |

Without options and [settings](../reference/configuration.md), `specknit verify` takes the default reports that exist. If there are both, name
them in the settings.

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
