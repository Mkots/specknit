# Reports of real test runs

`monorepo/` is a clean project with two Vitest packages and a Playwright package. `outcomes/` has one test for each
outcome that a runner can report. `reports/` in both holds what the JSON reporters wrote, with `/fixture` in place of the
directory they ran in. `tests/runners.rs` copies a project, puts its own directory there and runs `specknit verify`.

`./generate.sh` runs the tests again and replaces the reports. It needs Node.js and installs the versions in
`package.json` into a temporary directory. No browser is needed, because the Playwright tests open no page. After that,
review the difference and run `cargo nextest run`.
