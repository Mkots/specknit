# Reports and GitHub Actions

`lint`, `trace`, `verify`, `gate` and `untraced` can publish the report they print, and
[`matrix`](../verification/matrix.md) can write it as HTML. What they print stays the same.

`--html-report FILE` writes the full report as one HTML file without external assets. An existing file is replaced.
`verify` does not count such a report as a changed source file.

`--github-actions`, or the setting in [`specknit.toml`](../reference/configuration.md), appends to the files that GitHub Actions
provides:

- **Run summary** (`$GITHUB_STEP_SUMMARY`): the outcome, the key counts and up to 20 entries. The full report is in the
  log of the step.
- **Step outputs** (`$GITHUB_OUTPUT`), for conditions in later steps:

  | Output | Values |
  |---|---|
  | `ok` | `true` when the outcome is `clean`, otherwise `false` |
  | `outcome` | `clean`, `defects` or `error`, equal to the exit codes `0`, `1` and `2` |
  | `evaluation` | *Since 0.4.0.* Only of `gate`: `evaluated`, [`no_impact`](../verification/gate.md#only-what-a-change-affects), `no_requirements` or `not_started`, and *since 0.5.0* [`only_removed`](../guides/history.md#the-gate-demands-a-record) |
  | `scope` | *Since 0.7.0.* Only of `gate`: `full`, or `affected` if [only a part](../verification/gate.md#only-what-a-change-affects) was evaluated |

A destination whose variable is not set is skipped. If a destination cannot be written, the command names it, writes the
others, and exits with `2` unless it found defects. Wrong arguments are rejected before anything is published.
If `specknit.toml` is broken, only the destinations given as options record the error.

```yaml
- name: Verify requirements
  id: specknit_verify
  run: specknit verify --github-actions --html-report specknit-verify.html

- name: Upload verification report
  if: ${{ always() }}
  uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2
  with:
    name: specknit-verify
    path: specknit-verify.html

- name: Handle verification findings
  if: ${{ always() && steps.specknit_verify.outputs.outcome == 'defects' }}
  run: echo "See the verification report in the run summary."
```

## Code owners

With a `CODEOWNERS` file, the reports can show whom to contact about a finding:

```toml
[reports.codeowners]
enabled = true
format = "github"

[profiles.ci.reports.codeowners]
format = "gitlab"
```

- `lint` shows the owners of the file with the finding, `trace` those of the spec or code with the defect, and `verify`
  those of the test's source file. They are in the HTML reports and in the `--json` output of `lint` and `verify`. What
  `trace` prints stays the same as flashtrace's output.
- Without `path`, GitHub's order is `.github/`, the root, `docs/`, and GitLab's is the root, `docs/`, `.gitlab/`. All
  paths start at the root of the repository, also if the project is a subdirectory of it. A profile inherits `path`, so
  if you set it and the profiles differ in `format`, set it in both.
- On GitHub the last matching rule counts. On GitLab that applies in each section, and the report names the section.
- A missing file or a line that the platform would ignore gives a warning on the error stream and in the reports.
- Owners are shown as written in the file. They never change the outcome or the exit code.
