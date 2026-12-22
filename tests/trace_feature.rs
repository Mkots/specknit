//! `specknit trace --feature` narrows the report, not the analysis.

mod common;

use std::path::Path;

use common::{code, specknit, stderr, stdout};
use serde_json::Value;

fn write(root: &Path, file: &str, content: &str) {
    let path = root.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn requirement(group: &str, revision: u32) -> String {
    format!("`req:{group}/fr-001#{revision}`\n\nNeeds: impl, test\n")
}

/// `login` is complete, `billing` lacks its test.
fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir(root.join(".specify")).unwrap();
    write(root, "specs/001-login/spec.md", &requirement("login", 1));
    write(
        root,
        "specs/002-billing/spec.md",
        &requirement("billing", 1),
    );
    // written out whole, the tags would be items of this repository
    let tags = ["impl:login", "test:login", "impl:billing"];
    let code = tags.map(|tag| format!("// [{tag}/fr-001#1]\n")).concat();
    write(root, "src/app.rs", &code);
    dir
}

fn json(root: &Path, feature: &str) -> (i32, Value) {
    let output = specknit(root, &["trace", "--json", "--feature", feature]);
    let report = serde_json::from_str(&stdout(&output))
        .unwrap_or_else(|error| panic!("{error}: {}", stderr(&output)));
    (code(&output), report)
}

// [test:core/fr-003#1]
#[test]
fn a_complete_feature_is_clean_and_the_rest_is_counted() {
    let dir = project();
    assert_eq!(code(&specknit(dir.path(), &["trace"])), 1);
    let (exit, report) = json(dir.path(), "login");
    assert_eq!(exit, 0);
    assert_eq!(report["ok"], true);
    assert_eq!(report["summary"]["items"], 3);
    assert_eq!(report["view"]["group"], "login");
    assert_eq!(report["view"]["outsideDefectiveItems"], 1);
}

#[test]
fn an_incomplete_feature_reports_its_defects_only() {
    let dir = project();
    let output = specknit(dir.path(), &["trace", "--feature", "billing"]);
    assert_eq!(code(&output), 1);
    let text = stdout(&output);
    assert!(text.contains("needs test:billing/fr-001#1"), "{text}");
    assert!(!text.contains("login"), "{text}");
}

#[test]
fn group_directory_name_and_path_name_the_same_feature() {
    let dir = project();
    let expected = json(dir.path(), "login");
    for feature in ["001-login", "specs/001-login", "specs/001-login/"] {
        assert_eq!(json(dir.path(), feature), expected, "{feature}");
    }
}

#[test]
fn an_unknown_feature_is_a_usage_error() {
    let dir = project();
    let output = specknit(dir.path(), &["trace", "--feature", "nope"]);
    assert_eq!(code(&output), 2);
    assert!(stderr(&output).contains("001-login"));
}

#[test]
fn an_outdated_forwarding_stays_in_its_feature_and_out_of_others() {
    let dir = project();
    write(
        dir.path(),
        "specs/001-login/spec.md",
        &requirement("login", 2),
    );
    write(
        dir.path(),
        "specs/001-login/plan.md",
        "`dsn:login/fr-001#1`\n\nNeeds: impl, test\n\n`[req:login/fr-001#1 --> dsn:login/fr-001#1]`\n",
    );
    let (exit, report) = json(dir.path(), "login");
    assert_eq!(exit, 1);
    assert_eq!(report["problems"].as_array().unwrap().len(), 1);
    let (_, report) = json(dir.path(), "billing");
    assert_eq!(report["problems"].as_array().unwrap().len(), 0);
    assert_eq!(report["view"]["outsideProblems"], 1);
}

#[test]
fn verbose_shows_edges_that_leave_the_feature() {
    let dir = project();
    write(
        dir.path(),
        "specs/001-login/spec.md",
        "`req:login/fr-001#1`\n\nNeeds: impl, test, impl:billing/fr-001\n",
    );
    let output = specknit(dir.path(), &["trace", "-v", "--feature", "login"]);
    let text = stdout(&output).replace('\\', "/");
    assert_eq!(code(&output), 0, "{text}");
    assert!(
        text.contains("needs impl:billing/fr-001#1  ✔ src/app.rs:3"),
        "{text}"
    );
}

#[test]
fn works_from_inside_the_feature_directory() {
    let dir = project();
    let (exit, report) = json(&dir.path().join("specs/001-login"), "login");
    assert_eq!(exit, 0);
    assert_eq!(report["summary"]["items"], 3);
}
