# Contributing

A change of behaviour starts in the spec: `specs/` has the requirements, and `.specify/memory/constitution.md` the
principles. Tag the code and the test with the ID of the requirement. Edit templates and skills in `assets/`, never the
installed copies, and run `cargo run -- init` afterwards.

## Run the checks of CI

You need Rust, and these tools in the versions that the workflows name:

```sh
cargo install cargo-nextest --version 0.9.154 --locked
cargo install flashtrace --version 0.15.1 --locked
cargo install zizmor --version 1.33.1 --locked
go install github.com/google/osv-scanner/v2/cmd/osv-scanner@v2.8.1
go install github.com/betterleaks/betterleaks/v2@v2.0.3
```

| Check | Command |
|---|---|
| lint | `cargo fmt --all --check` and `cargo clippy --all-targets --locked -- -D warnings` |
| test | `FLASHTRACE_BIN=flashtrace cargo nextest run --locked --no-fail-fast`, then `cargo run -- --profile ci lint`, and the same with `trace` and `verify`, and `flashtrace` |
| installed copies | `cargo run -- init --force`, which must leave no difference in Git |
| minimum Rust version | `cargo +1.89 test --locked` |
| package (Linux) | `scripts/package.sh x86_64-unknown-linux-musl` and `scripts/smoke-test.sh dist/*.tar.gz`. Needs the Rust target and `musl-tools` |
| secrets | `betterleaks git . --revision HEAD --include merges --redact` |
| dependencies | `osv-scanner scan source --config osv-scanner.toml --lockfile Cargo.lock` |
| workflows | `zizmor .github` |

`cargo run -- verify` needs results that are newer than the sources, so run the tests again after each change.

## Rules for main

`.github/rulesets/main.json` is the ruleset of `main`. Changes arrive by pull request, all checks have to pass, and
force pushes and deletion are refused. GitHub does not read the file by itself. After a change, or when a job gets a new
name, a maintainer applies it:

```sh
# the first time
gh api repos/Mkots/specknit/rulesets --method POST --input .github/rulesets/main.json
# later, with the ID from `gh api repos/Mkots/specknit/rulesets`
gh api repos/Mkots/specknit/rulesets/ID --method PUT --input .github/rulesets/main.json
```

**Urgent fixes** also go through a pull request. If a check fails for a reason that has nothing to do with the fix, such
as an outage or a new advisory, an administrator can merge with "Merge without waiting for requirements to be met". Say
why in the pull request, and repair the check next. Nobody can push to `main` directly, administrators included.

## Dependencies

Dependabot proposes updates of crates and GitHub Actions every week. Actions stay pinned to a full commit SHA with the
version in a comment. These versions are raised by hand:

- `flashtrace` in `Cargo.toml`, `ci.yml` and this file, together with the conformance fixtures, see
  `tests/fixtures/conformance/README.md`
- nextest, OSV-Scanner, zizmor and Betterleaks in the workflows and in this file

The minimum Rust version is `rust-version` in `Cargo.toml`. Raising it is a minor release and is also noted in the
README.

## Versions

Releases follow [Semantic Versioning](https://semver.org). The interface is what a script can rely on: commands, options,
exit codes, JSON output, and the files in `.specify/`. Before 1.0, a minor version may break it, and a patch version does
not. The Rust library is internal and has no stable interface.

## Release

1. Raise `version` in `Cargo.toml`, run `cargo build` to update `Cargo.lock` and `cargo run -- init` to update the
   installed copies, and merge this as a pull request.
2. Optional dry run: start the [Release workflow](https://github.com/Mkots/specknit/actions/workflows/release.yml) by
   hand on `main`. It builds, packages and tests everything and publishes nothing. The archives are attached to the run.
   Every pull request does the same in its `package` jobs.
3. Tag the merged commit and push the tag:

   ```sh
   git switch main && git pull
   git tag v0.1.0 && git push origin v0.1.0
   ```

   The workflow checks that the tag fits `Cargo.toml` and is on `main`, repeats all checks of CI, and publishes the
   archives with checksums, release notes and provenance attestations. A version such as `0.2.0-rc.1` becomes a
   pre-release.
4. Verify the release: follow the installation in the README, including the checksum and `gh attestation verify`. Edit the
   release notes if the generated list does not explain a breaking change.

If the workflow fails before it publishes, fix the cause on `main`, delete the tag and set it again. Never move the tag of
a published release; publish a new patch version instead.

Only the job `publish` can write to the repository. It checks out no code and builds nothing. Jobs that run code of a
pull request have a read-only token and no secrets.
