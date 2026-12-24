# Reports of real test runs

`monorepo/` is a clean project with two Vitest packages and a Playwright package. `outcomes/` has one test for each
outcome that a runner can report, and for each way to declare a test. `reports/` in both holds what specknit's reporters
wrote. `tests/runners.rs` and `tests/reporters.rs` copy a project and run `specknit verify`.

`mise run reporters` packs the reporters and compares these reports with those of the lowest supported and of the current
versions of the runners. `./generate.sh PACKAGES` writes them again, with the versions in `package.json`. No browser is
needed, because the Playwright tests open no page. After that, review the difference and run `cargo nextest run`.
