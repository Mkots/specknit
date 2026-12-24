//! The material of the skill `specknit-review-tests`: its scope, and the example project in
//! `tests/fixtures/test-review/` with the expected findings. No model is called.

mod common;

use std::process::Command;

use common::example::{commit, edit, git};
use common::{Sandbox, field};
use serde_json::{Value, json};

const FIXTURE: &str = "tests/fixtures/test-review";

/// The example project, committed as `main`.
fn project() -> Sandbox {
    let project = Sandbox::copy_of(format!("{FIXTURE}/project"));
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);
    project
}

/// Add the second test and its helper.
fn add_second_test(project: &Sandbox) {
    let step = Sandbox::copy_of(format!("{FIXTURE}/second-test"));
    for file in ["tests/otp.rs", "tests/common/mod.rs"] {
        project.write(file, step.read(file));
    }
}

fn expected(step: &str) -> Vec<Value> {
    let fixture = Sandbox::copy_of(FIXTURE);
    let expected: Value = serde_json::from_str(&fixture.read("expected.json")).unwrap();
    expected[step].as_array().unwrap().clone()
}

/// Whether the tests of the example pass.
fn tests_pass(project: &Sandbox) -> bool {
    let mut cargo = Command::new(env!("CARGO"));
    cargo.args(["test", "--quiet", "--offline", "--no-fail-fast"]);
    cargo.current_dir(project.path());
    // What `scripts/evidence/collect.sh` sets for the tests of specknit would
    // also measure those of the example, whose programs are soon gone.
    for (name, _) in std::env::vars_os() {
        let text = name.to_string_lossy();
        let is_runner = text.starts_with("CARGO_TARGET_");
        if is_runner || text == "RUSTC_WORKSPACE_WRAPPER" {
            cargo.env_remove(&name);
        }
    }
    let output = cargo.output().expect("cargo can be started");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let compiled = stdout.contains("test result: ");
    assert!(compiled, "the example does not compile\n{stderr}");
    output.status.success()
}

// [test:test-review/fr-002#1]
#[test]
fn a_changed_test_is_in_scope_without_a_changed_requirement() {
    let project = project();
    add_second_test(&project);
    let review = project.run(&["review", "--base", "main", "--json"]);
    assert_eq!(review.assert_code(0).json()["changes"], json!([]));

    let impact = project.run(&["impact", "--base", "main", "--json"]);
    let impact = impact.assert_code(0).json();
    assert_eq!(field(&impact["changed"], "id"), ["req:otp/fr-001#1"]);
    let reasons = &impact["changed"][0]["reasons"];
    assert_eq!(field(reasons, "kind"), ["test"]);
    assert_eq!(field(&impact["tests"], "file"), ["tests/otp.rs"]);
    // The helper has no tag, so the skill has to look for the tests that use it.
    assert_eq!(impact["untraced_files"], json!(["tests/common/mod.rs"]));

    // Only the helper changes.
    commit(&project);
    edit(&project, "tests/common/mod.rs", "assert_eq!", "let _ = (");
    let impact = project.run(&["impact", "--base", "HEAD", "--json"]);
    let impact = impact.assert_code(0).json();
    assert_eq!(impact["changed"], json!([]));
    assert_eq!(impact["untraced_files"], json!(["tests/common/mod.rs"]));

    let skill = include_str!("../assets/skills/specknit-review-tests/SKILL.md");
    for rule in [
        "specknit impact --base <revision> --json",
        "whatever the reason",
        "go through `untraced_files`",
        "list it as unresolved",
    ] {
        assert!(skill.contains(rule), "{rule}");
    }
}

// [test:test-review/fr-009#1]
mod expected_findings {
    use super::*;

    #[test]
    fn name_requirements_and_places_that_exist() {
        let project = project();
        for step in ["first", "second"] {
            if step == "second" {
                add_second_test(&project);
            }
            project.run(&["trace"]).assert_code(0);
            for finding in expected(step) {
                let id = finding["requirement"].as_str().unwrap();
                project.run(&["query", id]).assert_code(0);
                for place in finding["evidence"].as_array().unwrap() {
                    let (file, text) = place.as_str().unwrap().split_once(": ").unwrap();
                    assert!(project.read(file).contains(text), "{place}");
                }
            }
        }
        let every = project.run(&["matrix", "--json"]).assert_code(0).json();
        let reviewed = expected("first");
        for id in field(&every["rows"], "id") {
            assert!(reviewed.iter().any(|f| f["requirement"] == id), "{id}");
        }
    }

    /// Break the behaviour of each condition. Only the tests of a covered one
    /// may notice.
    #[test]
    fn agree_with_what_the_tests_notice() {
        let project = project();
        let mut checked = 0;
        for step in ["first", "second"] {
            if step == "second" {
                add_second_test(&project);
            }
            assert!(tests_pass(&project), "{step}");
            for finding in expected(step) {
                let Some(change) = finding["break"].as_array() else {
                    continue;
                };
                let change: Vec<&str> = change.iter().map(|part| part.as_str().unwrap()).collect();
                let original = project.read(change[0]);
                edit(&project, change[0], change[1], change[2]);
                let is_covered = finding["verdicts"] == json!(["covered"]);
                assert_eq!(tests_pass(&project), !is_covered, "{finding}");
                project.write(change[0], original);
                checked += 1;
            }
        }
        assert_eq!(checked, 20);
    }
}
