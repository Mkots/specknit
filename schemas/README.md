# Specknit test report

The format in which a test runner tells specknit what it executed. [`test-report.v1.schema.json`](test-report.v1.schema.json) has
all fields, and [`examples/`](examples) has reports that a reader has to accept (`valid/`), that the schema refuses
(`malformed/`), and that fit the schema and cannot be true (`contradictory/`).

`@mkots/specknit-vitest` and `@mkots/specknit-playwright` write it, and `specknit verify` reads it. Another reporter can write it,
too, see [Writing a reporter](../docs/guides/writing-a-reporter.md). To find the test at a tag, specknit reads the source, which it can
do for JavaScript and TypeScript. [`conformance/`](conformance) has the reports of each case of `specknit reporter conformance`, as they
should be (`valid/`) and with a mistake (`broken/`).

## One report

A report is about one process of a runner, and says what happened. It does not name requirements and does not judge.

| Field | Meaning |
|---|---|
| `runId` | Joins the reports of one run, such as a workflow in CI. specknit refuses reports of different runs, and different commits in one run unless its ID is `local` |
| `sourceId` | What is run as a whole. Two configurations of a runner are two sources, even in one directory |
| `shard` | The part of the source that this process ran. Without shards `1` of `1` |
| `root` | The directory of the tests, from the root of the project, which is the directory with `.specify/` |
| `commit` | Only if there was no change to commit. It lets the report be used in another checkout of the same commit. All shards of a source need the same one, or none |
| `workingTree` | What was tested if there were changes: the `commit`, and in `files` each file of the project that differed from it, with the ID that `git hash-object` gives to its content, or `null` if it was gone. Ignored files are left out. Taken when the run starts. Without it and without `commit`, a reader only has the times of the files |

Paths use `/`, are relative and stay inside. `file` starts at `root`. Lines and columns start at 1, and a column counts UTF-16
units, as JavaScript does. The position of a test is the point that the runner takes from the stack trace of its declaration.

## Three different questions

- **Was everything meant to run?** `scope` is `full` if nothing but the configuration chose the tests. A shard is `full` if the
  shards together are. `unknown` is the right answer if the runner does not tell.
- **Did the runner get to its end?** `complete` is `false` if it was interrupted or crashed. A reporter writes such a report when
  a run starts, so that a crash cannot leave an older one in place.
- **What came out?** `status` for the run, `status` for each test.

## Tests

- Every case has an entry: each row of a table, each repetition, each project or browser. `id` tells them apart within the report.
  Titles need not be unique.
- Every collected test has an entry. `skipped` was declared or filtered so, `not-run` should have run and never started.
- `status` is what happened, and `expectedStatus` what the test declares. A test that is expected to fail and does is `failed` in
  both, and the run can be `passed`.
- `attempts` has the retries in order. If the runner does not tell, the field is absent.

An error outside of a test is in `errors`, with a `file` if it is about one, and a `suite` if it comes from a hook of it. Without a
`file`, it is about the whole run. Output, attachments and the environment do not belong in a report.

## Compatibility

`schemaVersion` changes only if a reader of the old version would misunderstand a report: when a field gets another meaning, a
required field goes, or a list of values gets a new one. It does not follow the version of a package.

Within a version, only optional fields are added. A reader ignores fields that it does not know, and refuses versions and values
that it does not know.
