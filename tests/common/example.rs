//! A copy of `examples/turborepo`, and Git around it.

use std::path::Path;

use super::{CliResult, Sandbox};

const EXAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/turborepo");
/// What working with the example leaves in it.
const GENERATED: [&str; 4] = ["node_modules", ".turbo", "reports", "test-results"];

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
