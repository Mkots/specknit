# Focused test runs

`specknit tests` plans the tests for the current change in a pnpm workspace, with or without Turborepo:

```sh
specknit tests --base origin/main
```

- It selects packages with changed files and packages with tests for a requirement that changed, or whose code did.
  Packages that only depend on a changed one are listed apart, because they might be affected.
- It prints the commands with the names and scripts of the repository, and the reports that they should write. It does
  not run them. *Since 0.7.0* they use Turborepo for each task that its configuration has, and not only for `test`.
- It lists changed files without a tag, and recommends the full suite if the scope is uncertain, for example after a
  change in the lock file.
- It shows for each tagged test whether it passed, failed, was skipped, is outdated, or has no result.

The result is always partial and the exit code `0`. After these tests, [`specknit gate --base`](gate.md#only-what-a-change-affects) with the
same revision gives the verdict on what the change affects. Both use the same selection.

## A plan for CI

*Since 0.7.0.*

`specknit tests --base REVISION --json` has a field `execution` for a workflow that starts one job for each suite. The text of the other fields is for people, so do
not parse it.

| Field | Content |
|---|---|
| `version` | `1`. It is raised when a field changes its meaning or goes away. New fields can come at any time |
| `state` | `ready`: run the units. `nothing`: the change needs no tests, or only changed packages without any. `unresolved`: tests have to run, and it is not known how, so let CI fail |
| `scope` | `affected`, `full`, `no_impact` or `only_removed`. A changed package without a requirement has units although the scope is `no_impact` |
| `base`, `head`, `uncommitted` | The merge base and the commit that is checked out, and whether files differ from it |
| `requirements` | Those that `gate --base` evaluates, each with its `reasons`. Not filled if a change without bounds selects all of them |
| `fallback` | Why everything has to run |
| `units` | See below |
| `suites` | `selected` and `total`, the number of units now and in a full run |
| `problems` | For `unresolved`: what is missing in the settings. There are no units then |

A unit is one command that writes whole reports:

```json
{
  "id": "example-web-test-unit",
  "package": "@example/web",
  "dir": "apps/web",
  "task": "test:unit",
  "tool": "turbo",
  "command": ["pnpm", "exec", "turbo", "run", "test:unit", "--filter=@example/web"],
  "shard": null,
  "reports": [
    { "runner": "specknit", "source": "web", "root": "apps/web", "results": ".specknit/results", "projects": [] }
  ]
}
```

- `command` is a program with its arguments. Start it without a shell, in the root of the project. Turborepo runs what the task depends on before, such as `^build`.
- `id` is unique in the plan, and fits the name of an artifact.
- `--force` is in the command unless the task has `"cache": false`, because a restored report is as old as its run.
- Each suite runs as a whole. Do not add a filter of Git, of Turborepo or for names of tests: the gate would miss the rest.

### Which task writes a report

A package with one script for its tests, `test` or one such as `test:unit`, needs no setting. If it has several, name the `task` of each report:

```toml
[[verify.reports]]
runner = "specknit"
source = "web"
root = "apps/web"
task = "test:unit"

[[verify.reports]]
runner = "specknit"
source = "web-contract"
root = "apps/web"
task = "test:contract"
```

- `task` is a script in the `package.json` of the package with the `root`. Without a `root`, it is one of the root of the project, and it runs with every plan
  that has units, because the gate always asks for this report.
- Reports with the same `task` belong to one unit.
- With `shards = 3`, there are three units, each with `--shard=1/3` and so on. Vitest and Playwright know this option.
- If a package has entries, scripts that none of them names do not run.

### The gate does not trust the plan

[`specknit gate --base`](gate.md#only-what-a-change-affects) with the same base finds out by itself what the change affects. A unit that did not run is a missing report, and no pass.
[CI](../integrations/ci.md#one-job-for-each-suite) has the workflow.
