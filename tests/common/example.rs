//! A copy of `examples/turborepo`, and Git around it.

use std::path::Path;

use jiff::{SignedDuration, Timestamp};

use super::report::Report;
use super::{CliResult, Sandbox};

const EXAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/turborepo");
/// What working with the example leaves in it.
const GENERATED: [&str; 5] = [
    "node_modules",
    ".turbo",
    ".specknit",
    "dist",
    "test-results",
];

/// A copy of the example, as it is checked in.
pub fn example() -> Sandbox {
    let sandbox = Sandbox::new();
    copy(&sandbox, Path::new(""));
    sandbox
}

fn copy(sandbox: &Sandbox, dir: &Path) {
    for entry in std::fs::read_dir(Path::new(EXAMPLE).join(dir)).unwrap() {
        let entry = entry.unwrap();
        let path = dir.join(entry.file_name());
        if GENERATED.iter().any(|name| entry.file_name() == *name) {
            continue;
        }
        if entry.file_type().unwrap().is_dir() {
            copy(sandbox, &path);
        } else {
            sandbox.write(&path, std::fs::read(entry.path()).unwrap());
        }
    }
}

/// Like [`example`], committed as `main` in a repository of its own. Changes
/// belong to the branch `work`.
pub fn repository() -> Sandbox {
    let project = example();
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);
    git(&project, &["switch", "--quiet", "--create", "work"]);
    project
}

#[track_caller]
pub fn git(sandbox: &Sandbox, args: &[&str]) -> CliResult {
    let user = ["-c", "user.name=Test", "-c", "user.email=test@example.com"];
    let settings = ["-c", "commit.gpgsign=false"];
    let result = sandbox.run_program("git", &[&user[..], &settings, args].concat());
    result.assert_code(0);
    result
}

#[track_caller]
pub fn commit(sandbox: &Sandbox) {
    git(sandbox, &["add", "--all"]);
    git(sandbox, &["commit", "--quiet", "--message", "change"]);
}

/// Replace a part of a file, which has to be there.
#[track_caller]
pub fn edit(sandbox: &Sandbox, file: &str, from: &str, to: &str) {
    let text = sandbox.read(file);
    assert!(text.contains(from), "{from} is not in {file}");
    sandbox.write(file, text.replace(from, to));
}

/// The report of Vitest about a package of the example.
#[track_caller]
pub fn vitest(project: &Sandbox, package: &str, by_name: &str, started: Timestamp) {
    let file = "src/index.test.ts";
    let source = package.rsplit('/').next().unwrap();
    let mut report = Report::new("vitest", source, package)
        .started(started)
        .test(project, file, "greets by name", by_name)
        .test(project, file, "greets without a name", "passed");
    if package == "apps/web" {
        report = report.test(project, file, "shows markup in a name as text", "passed");
        contract(project, started);
    }
    report.write(project);
}

/// The report about the other suite of `apps/web`, which has no tag.
#[track_caller]
pub fn contract(project: &Sandbox, started: Timestamp) {
    let (file, title) = ("contract/page.test.ts", "sends a whole HTML document");
    Report::new("vitest", "web-contract", "apps/web")
        .started(started)
        .test(project, file, title, "passed")
        .write(project);
}

/// The report of Playwright about the example.
#[track_caller]
pub fn playwright(project: &Sandbox, on_phone: &str) {
    let (file, title) = ("tests/greeting.spec.ts", "greets the world");
    Report::new("playwright", "e2e", "e2e")
        .test_in(project, file, title, "desktop", "passed")
        .test_in(project, file, title, "phone", on_phone)
        .write(project);
}

pub fn after_the_sources() -> Timestamp {
    Timestamp::now() + SignedDuration::from_mins(1)
}
