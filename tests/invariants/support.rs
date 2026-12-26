//! What several invariants need.

use std::path::Path;

use serde_json::Value;

use crate::common::example::edit;
use crate::common::workspace::{HELPER, spec, workspace};
use crate::common::{Sandbox, field};

/// Every command that prints JSON about a project with the requirement
/// `cart/fr-001` and the base `main`.
pub const COMMANDS: [&[&str]; 22] = [
    &["check", "--json"],
    &["lint", "--json"],
    &["trace", "--json"],
    &["verify", "--json"],
    &["gate", "--json"],
    &["gate", "--json", "--base", "main"],
    &["matrix", "--json"],
    &["status", "--base", "main", "--json"],
    &["explain", "cart/fr-001", "--base", "main", "--json"],
    &["revision", "check", "--base", "main", "--json"],
    &["policy", "diff", "--base", "main", "--json"],
    &["query", "cart", "--upstream", "--json"],
    &["query", "lone", "--downstream", "--json"],
    &["impact", "--requirement", "lone/fr-001", "--json"],
    &["impact", "--base", "main", "--json"],
    &["review", "--base", "main", "--json"],
    &["tests", "--base", "main", "--json"],
    &["scenarios", "--feature", "cart", "--json"],
    &["edges", "--feature", "cart", "--json"],
    &["untraced", "--json"],
    &["context", "--feature", "cart", "--json"],
    &["context", "--base", "main", "--brief", "--json"],
];

/// A workspace with one defect of each kind, in different requirements.
pub fn broken() -> Sandbox {
    let project = workspace();
    edit(&project, HELPER, "toBe(1)", "toBeTruthy()");
    edit(&project, "packages/lone/lone.ts", "impl:lone/fr-001#1", "");
    edit(&project, &spec("gift"), "It MUST", "It really MUST");
    edit(
        &project,
        "specs/001-shop/scenarios.md",
        "| shop works |",
        "| shop runs |",
    );
    project
}

pub fn codes(report: &Value) -> Vec<&str> {
    field(&report["findings"], "code")
}

/// Every file below a directory of the project, with paths from its root.
pub fn files(project: &Sandbox, dir: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut open = vec![project.path().join(dir)];
    while let Some(dir) = open.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                open.push(path);
            } else {
                found.push(relative(project, &path));
            }
        }
    }
    found.sort_unstable();
    found
}

fn relative(project: &Sandbox, path: &Path) -> String {
    let path = path.strip_prefix(project.path()).unwrap();
    path.to_str().unwrap().to_string()
}

/// Copy these files in this order, which can decide how a directory lists them.
pub fn copy<'a>(project: &Sandbox, files: impl Iterator<Item = &'a String>) -> Sandbox {
    let copy = Sandbox::new();
    for file in files {
        let content = std::fs::read(project.path().join(file)).unwrap();
        copy.write(file, content);
    }
    copy
}
