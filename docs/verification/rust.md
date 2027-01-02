# Rust tests

[cargo-nextest](https://nexte.st) is needed because `cargo test` has no stable output for programs. Tell nextest to
write a report in `.config/nextest.toml`:

```toml
# .config/nextest.toml
experimental = ["setup-scripts"]

[scripts.setup.specknit]
command = "specknit fingerprint"

[[profile.default.scripts]]
filter = "all()"
setup = "specknit"

[profile.default.junit]
path = "junit.xml"
report-skipped = "all"
```

The last line needs nextest 0.9.143 or newer. It lists the tests that did not run, including those that macros generate
and specknit cannot see in the source.

*Since 0.4.0.*

The setup script records in `.specknit/runs/` [which files the run tests](test-results.md#the-files-that-were-tested). It needs a
Git repository with a commit. Before 0.4.0, leave out everything above `[profile.default.junit]`.

Then run the tests and verify:

```sh
cargo nextest run --no-fail-fast
specknit verify
```

A tag for several tests goes in front of the `mod` line.

## Several jobs

*Since 0.5.0.*

The results of a Cargo workspace have to come from one run. With `--partition`, or with one job for each package, every job has a run of
its own, and nothing in the reports says whether a part is missing. Two such reports about one workspace are refused with exit code `2`.

- To verify, run all tests of the workspace in one job. [`cargo nextest archive`](https://nexte.st/docs/ci-features/archiving/) can
  build them before in another one. Partitions can still give a faster first answer in jobs of their own.
- To verify what partitions ran, join their reports to one before. That is safe only if you know that no part is missing: with
  `report-skipped = "all"`, every part lists all tests and says which ones belong to another part. The CI of specknit does so with
  [`merge-partitions.py`](../../scripts/ci/merge-partitions.py), which also joins the [execution evidence](#execution-evidence) of the parts.
- Separate Cargo workspaces in one repository can each have their job and their report. Name the `root` of each in
  [`specknit.toml`](../reference/configuration.md).
- Reports of Vitest and Playwright next to the one of nextest are no problem.

## Execution evidence

A tagged test can pass although it never reaches the code, for example because it returns early. The coverage of the whole
suite does not show that if another test runs the code. For Rust, `specknit verify` can compare each test with the code
that is linked to its requirement. This is off by default.

**Collect.** Copy [`scripts/evidence/`](../../scripts/evidence) into your project and run it in the root of the workspace. It
needs `specknit` on the `PATH`, or its path in `SPECKNIT`, and runs `cargo nextest run` with the arguments you give it:

```sh
rustup component add llvm-tools
scripts/evidence/collect.sh --no-fail-fast
specknit verify --evidence target/specknit/evidence
```

```text
app/fr-001#1   app::it doubles::calls_the_code   passed   hit
  hit       src/lib.rs:1   double
app/fr-001#1   app::it doubles::returns_early   passed   miss
  miss      src/lib.rs:1   double

Summary
  ...
  execution   1 hit, 1 miss, 0 unknown of 2: 50.0%
```

- A **hit** means that the test, or a program it started, ran the body of at least one linked function. It does not mean
  that the test checks the result. That is still for a reviewer to see.
- A **miss** means that all linked functions were measured and none ran.
- Everything else is **unknown**, with the reason: evidence that is missing or of another run, a test that did not pass, a
  function that was not compiled, or a tag that is not immediately before a function. Only comments and attributes may be
  between them.
- If a test is repeated, only the attempt that passed counts. A tag in front of a module stands for each of its tests.

**Hold a minimum.** Gaps do not change the exit code. With `--min-hit-percent 80`, `verify` exits `1` if fewer than 80%
of the pairs of a test and a requirement have a hit. Misses and unknown results count as pairs without a hit. The
settings can also be in [`specknit.toml`](../reference/configuration.md), for example only for CI:

```toml
[profiles.ci.verify.evidence]
path = "target/specknit/evidence"
min_hit_percent = 80
```

**What is exported.** *Since 0.10.0.* An export of the coverage has all files of a program, for each test. So the scripts ask
`specknit coverage-files --run-id ID` which files have the code of a test's requirements, and export only those. The list comes from
the report of nextest that `specknit verify` reads, and the scripts exit with `2` if it cannot be used. Tests without a requirement
have no coverage. After you link a test or code to another requirement, collect again. For specknit with 1,331 tests, this is 27 MB
instead of 3.7 GB.

**Cost.** The recipe needs cargo-nextest 0.9.116 or newer and nothing experimental. It compiles the workspace a second time
with instrumentation, but not the dependencies. For specknit with 343 tests on 4 cores, the tests took as long as without
it (about 20 seconds), and the export about 8 seconds more. It replaces the evidence of the
previous run.

**Limits.** A process that is killed, or that replaces itself with another program, leaves no profile, so code that only it
ran looks like a miss. So does code in a program that the recipe did not build. A `const fn` can run at compile time, so it
is unknown instead of a miss. The recipe sets Cargo's target runner and `RUSTC_WORKSPACE_WRAPPER`, and replaces those that
you use. It is tested on Linux. specknit reads only `RUN/*/attempt` and `RUN/*/coverage.json` in the directory, so another
recipe can write them too.
