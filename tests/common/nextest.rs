//! Reports of nextest, without running anything.

use super::example::after_the_sources;
use super::{Sandbox, tag};

pub const RUNS: [&str; 2] = [
    "11111111-0000-4000-8000-000000000001",
    "22222222-0000-4000-8000-000000000002",
];

/// A Cargo workspace in `dir` with the package and requirement `name`, whose tag
/// is at a module with the tests `a` and `b`.
pub fn cargo_workspace(project: &Sandbox, dir: &str, name: &str) {
    project.write(
        format!("{dir}/Cargo.toml"),
        format!("[package]\nname = \"{name}\"\nedition = \"2024\"\n\n[workspace]\n"),
    );
    project.write(
        format!("{dir}/src/lib.rs"),
        tag(&format!("test:{name}/fr-001#1"))
            + "mod t {\n    #[test]\n    fn a() {}\n    #[test]\n    fn b() {}\n}\n",
    );
    project.write(
        format!("specs/001-{name}/spec.md"),
        format!("# Feature Specification: {name}\n\n`req:{name}/fr-001#1`\n\nIt.\n\nNeeds: test\n"),
    );
}

/// The report of a run in which these tests of [`cargo_workspace`] passed.
pub fn run_of(project: &Sandbox, file: &str, name: &str, id: Option<&str>, tests: &[&str]) {
    let id = id.map_or(String::new(), |id| format!(" uuid=\"{id}\""));
    let cases = tests.iter();
    let cases = cases.map(|test| format!("<testcase name=\"t::{test}\"/>"));
    let cases: String = cases.collect();
    let started = after_the_sources();
    project.write(
        file,
        format!(
            "<testsuites timestamp=\"{started}\"{id}><testsuite name=\"{name}\">{cases}</testsuite></testsuites>"
        ),
    );
}

/// An entry of the settings.
pub fn entry(results: &str, root: &str) -> String {
    format!(
        "[[verify.reports]]\nrunner = \"nextest\"\nresults = \"{results}\"\nroot = \"{root}\"\n\n"
    )
}
