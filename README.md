# specknit

A single-binary counterpart to [GitHub Spec Kit](https://github.com/github/spec-kit) for personal use, written in
Rust. It keeps the workflow (constitution, specify, clarify, plan, tasks, analyze, implement, converge) and makes every
requirement traceable with [flashtrace](https://flashtrace.github.io/). Specs, code and tests produced with specknit
can be checked by an unmodified `flashtrace`.

Status: MVP. Claude Code is the only supported agent.

## Try it

Requires Rust 1.89 or newer.

```sh
cargo install --git https://github.com/Mkots/specknit   # or, in a clone: cargo install --path .

mkdir demo && cd demo && git init
specknit init
specknit check
claude
```

Then, in Claude Code:

1. `/specknit-constitution` sets the project's principles (optional).
2. `/specknit-specify <what you want to build>` writes the spec. Each requirement gets an ID.
3. `/specknit-clarify` resolves open questions, and `/specknit-checklist <area>` tests how well the requirements are
   written (both optional).
4. `/specknit-plan` and `/specknit-tasks` write the plan and the task list.
5. `/specknit-analyze` checks the documents against each other (optional).
6. `/specknit-implement` writes code and tests and tags them with the requirement IDs.
7. `/specknit-converge` compares the code with the documents and adds what is missing as new tasks. Repeat steps 6 and 7
   until it finds nothing.

Claude Code asks before it runs `specknit`; allow `specknit` commands for the project to avoid repeated questions.

`specknit trace` shows where you stand at any point. It exits `1` until the code and tests exist. To see how a changed
requirement is caught, raise the `#1` of one ID in the finished `spec.md` to `#2` and run `specknit trace` or
`flashtrace` again: both list the code and test written for the old revision.

## Commands

| Command | Purpose |
|---|---|
| `specknit init [DIR] [--agent claude] [--force]` | Create `.specify/` and the agent skills. Files you edited are kept unless `--force` is given |
| `specknit check` | Report required tools and project health |
| `specknit feature new <description> [--short-name X]` | Create `specs/NNN-name/spec.md` with its own ID group |
| `specknit feature status` | Show the active feature, its documents and the next step |
| `specknit plan setup`, `specknit tasks setup` | Create the document from its template |
| `specknit lint` | Find what flashtrace skips without a word, such as malformed IDs and indented keywords |
| `specknit trace [--feature X] [-v]` | Run flashtrace over the whole project |
| `specknit verify [--results FILE]` | Check that the tagged tests passed in the last test run (Rust with cargo-nextest) |

`lint`, `trace` and `verify` also take `--github-actions` and `--html-report FILE`, see [Reports](#reports).

All except `init` accept `--json`. Exit codes are flashtrace's: `0` clean, `1` defects found, `2` could not run.

`trace` without `--feature` prints exactly what `flashtrace` prints. With `--feature`, the whole project is still
analyzed, but the report and the exit code cover one feature; defects elsewhere are only counted.

## How requirements are written

The directory `specs/001-login/` owns the ID group `login`. In its `spec.md`, FR-001 is a heading, followed by its ID
alone on a line in backticks (`req:login/fr-001#1`), the statement, and a line `Needs: impl, test`. Code and tests carry
the tags `[impl:login/fr-001#1]` and `[test:login/fr-001#1]` in comments. When the meaning of a requirement changes,
raise the number after `#`: the trace then lists the code and tests that were written for the old revision.

A tag proves that a test exists, not that it passes. For that, see the next section.

## Test results

`specknit verify` combines the trace with the results of a test run. So far it supports Rust tests that run with
[cargo-nextest](https://nexte.st), because `cargo test` has no stable output for programs. Tell nextest to write a report
in `.config/nextest.toml`:

```toml
[profile.default.junit]
path = "junit.xml"
report-skipped = "all"
```

The last line needs nextest 0.9.143 or newer. It lists the tests that did not run, including those that macros generate
and specknit cannot see in the source.

Then run the tests and verify:

```sh
cargo nextest run --no-fail-fast
specknit verify
```

- A requirement counts only if the test at its tag passed. A failed, skipped or missing test is a defect. A test that
  passed after a retry counts, but is named.
- A tag belongs to the test function that follows it. If several tests check one requirement, put them into a module and
  place the tag in front of the `mod` line: then all of them have to pass.
- Results that are older than a source file are refused. Files that `.gitignore` or `.ignore` hides, such as fixtures,
  are not compared.
- Only `test` tags are checked, and tagged tests in other languages are reported as not supported.

## Reports

`lint`, `trace` and `verify` can publish the report they print. What they print stays the same.

`--html-report FILE` writes the full report as one HTML file without external assets. An existing file is replaced.
`verify` does not count such a report as a changed source file.

`--github-actions` appends to the files that GitHub Actions provides:

- **Run summary** (`$GITHUB_STEP_SUMMARY`): the outcome, the key counts and up to 20 entries. The full report is in the
  log of the step.
- **Step outputs** (`$GITHUB_OUTPUT`), for conditions in later steps:

  | Output | Values |
  |---|---|
  | `ok` | `true` when the outcome is `clean`, otherwise `false` |
  | `outcome` | `clean`, `defects` or `error`, equal to the exit codes `0`, `1` and `2` |

A destination whose variable is not set is skipped. If a destination cannot be written, the command names it, writes the
others, and exits with `2` unless it found defects. Wrong arguments are rejected before anything is published.

```yaml
- name: Verify requirements
  id: specknit_verify
  run: specknit verify --github-actions --html-report specknit-verify.html

- name: Upload verification report
  if: ${{ always() }}
  uses: actions/upload-artifact@v4
  with:
    name: specknit-verify
    path: specknit-verify.html

- name: Handle verification findings
  if: ${{ always() && steps.specknit_verify.outputs.outcome == 'defects' }}
  run: echo "See the verification report in the run summary."
```

## Developing specknit

specknit is specified with itself: the requirements are in `specs/`, the principles in
`.specify/memory/constitution.md`. CI runs `specknit lint`, `specknit trace`, `specknit verify` and the official
`flashtrace` on this repository, so a change of behaviour starts in the spec. `specknit verify` needs the tests to run
with `cargo nextest run`; `cargo test` works too, but leaves no results.

Edit templates and skills in `assets/`, never the installed copies in `.specify/templates/` and `.claude/skills/`. After
a change, run `cargo run -- init` to update the copies. Test fixtures are hidden from the trace by `.ignore`.

## License

MIT. Templates and skills are adapted from Spec Kit (MIT, Copyright GitHub, Inc.); see `LICENSE-spec-kit` next to them.
flashtrace and MiniJinja are linked as libraries under Apache-2.0.
