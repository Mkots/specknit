//! `specknit trace --feature` narrows the report, not the analysis.

mod common;

use common::Sandbox;

fn requirement(group: &str, revision: u32) -> String {
    format!("`req:{group}/fr-001#{revision}`\n\nNeeds: impl, test\n")
}

/// `login` is complete, `billing` lacks its test.
fn project() -> Sandbox {
    let project = Sandbox::new();
    std::fs::create_dir(project.path().join(".specify")).unwrap();
    project.write("specs/001-login/spec.md", requirement("login", 1));
    project.write("specs/002-billing/spec.md", requirement("billing", 1));
    // written out whole, the tags would be items of this repository
    let tags = ["impl:login", "test:login", "impl:billing"];
    let code = tags.map(|tag| format!("// [{tag}/fr-001#1]\n")).concat();
    project.write("src/app.rs", code);
    project
}

// [test:core/fr-003#1]
#[test]
fn a_complete_feature_is_clean_and_the_rest_is_counted() {
    let project = project();
    project.run(&["trace"]).assert_code(1);
    let result = project.run(&["trace", "--json", "--feature", "login"]);
    let report = result.assert_code(0).json();
    assert_eq!(report["ok"], true);
    assert_eq!(report["summary"]["items"], 3);
    assert_eq!(report["view"]["group"], "login");
    assert_eq!(report["view"]["outsideDefectiveItems"], 1);
}

#[test]
fn an_incomplete_feature_reports_its_defects_only() {
    let project = project();
    let result = project.run(&["trace", "--feature", "billing"]);
    let text = result.assert_code(1).stdout();
    assert!(text.contains("needs test:billing/fr-001#1"), "{text}");
    assert!(!text.contains("login"), "{text}");
}

#[test]
fn group_directory_name_and_path_name_the_same_feature() {
    let project = project();
    let expected = project
        .run(&["trace", "--json", "--feature", "login"])
        .assert_code(0)
        .json();
    for feature in ["001-login", "specs/001-login", "specs/001-login/"] {
        let result = project.run(&["trace", "--json", "--feature", feature]);
        assert_eq!(result.assert_code(0).json(), expected, "{feature}");
    }
}

#[test]
fn an_unknown_feature_is_a_usage_error() {
    let project = project();
    let result = project.run(&["trace", "--feature", "nope"]);
    assert!(
        result.assert_code(2).stderr().contains("001-login"),
        "{result}"
    );
}

#[test]
fn an_outdated_forwarding_stays_in_its_feature_and_out_of_others() {
    let project = project();
    project.write("specs/001-login/spec.md", requirement("login", 2));
    project.write(
        "specs/001-login/plan.md",
        "`dsn:login/fr-001#1`\n\nNeeds: impl, test\n\n`[req:login/fr-001#1 --> dsn:login/fr-001#1]`\n",
    );
    let result = project.run(&["trace", "--json", "--feature", "login"]);
    let report = result.assert_code(1).json();
    assert_eq!(report["problems"].as_array().unwrap().len(), 1);
    let result = project.run(&["trace", "--json", "--feature", "billing"]);
    let report = result.assert_code(1).json();
    assert_eq!(report["problems"].as_array().unwrap().len(), 0);
    assert_eq!(report["view"]["outsideProblems"], 1);
}

#[test]
fn verbose_shows_edges_that_leave_the_feature() {
    let project = project();
    project.write(
        "specs/001-login/spec.md",
        "`req:login/fr-001#1`\n\nNeeds: impl, test, impl:billing/fr-001\n",
    );
    let result = project.run(&["trace", "-v", "--feature", "login"]);
    let text = result.assert_code(0).stdout().replace('\\', "/");
    assert!(
        text.contains("needs impl:billing/fr-001#1  ✔ src/app.rs:3"),
        "{text}"
    );
}

#[test]
fn works_from_inside_the_feature_directory() {
    let project = project();
    let result = project.run_in(
        "specs/001-login",
        &["trace", "--json", "--feature", "login"],
    );
    let report = result.assert_code(0).json();
    assert_eq!(report["summary"]["items"], 3);
}
