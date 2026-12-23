//! `specknit impact`: before a change, and since a Git revision.

mod common;

use common::example::{commit, edit, git};
use common::{Sandbox, dependency_case, field, tag};
use serde_json::{Value, json};

const AUTH: &str = "specs/001-auth/spec.md";
const CONSUMERS: [&str; 3] = [
    "req:billing/fr-008#1",
    "req:permissions/fr-003#1",
    "req:billing/fr-007#1",
];

#[track_caller]
fn impact(project: &Sandbox, args: &[&str]) -> Value {
    let args = [&["impact", "--json"], args].concat();
    project.run(&args).assert_code(0).json()
}

/// A case committed as `main`, with the branch `work` for changes.
fn repository(case: &str) -> Sandbox {
    let project = dependency_case(case);
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);
    git(&project, &["switch", "--quiet", "--create", "work"]);
    project
}

/// The basis of each entry of a list.
fn all_are(list: &Value, basis: &str) -> bool {
    field(list, "basis").iter().all(|found| *found == basis)
}

// [test:impact/fr-001#1]
#[test]
fn a_requirement_a_file_or_a_comparison_is_needed() {
    let project = repository("current");
    for (args, id) in [
        (&["--requirement", "auth/fr-001"][..], "req:auth/fr-001#2"),
        (
            &["--file", "src/permissions.rs"],
            "req:permissions/fr-003#1",
        ),
    ] {
        assert_eq!(field(&impact(&project, args)["changed"], "id"), [id]);
    }
    let both = [
        "--requirement",
        "auth/fr-001",
        "--requirement",
        "permissions/fr-003",
    ];
    assert_eq!(field(&impact(&project, &both)["changed"], "id").len(), 2);
    assert_eq!(impact(&project, &["--base", "main"])["changed"], json!([]));

    let result = project.run(&["impact", "--requirement", "auth/fr-01"]);
    let message = result.assert_code(2).stderr();
    assert!(
        message.contains("did you mean req:auth/fr-001#2?"),
        "{result}"
    );
    for args in [
        &["impact"][..],
        &["impact", "--file", "src/gone.rs"],
        &["impact", "--base", "gone"],
        &["impact", "--base", "main", "--file", "src/auth.rs"],
    ] {
        project.run(args).assert_code(2);
    }
}

// [test:impact/fr-002#1]
mod the_affected_requirements {
    use super::*;

    #[test]
    fn follow_from_a_definition_or_possibly_from_a_file() {
        let project = dependency_case("current");
        let report = impact(&project, &["--requirement", "auth/fr-001"]);
        assert_eq!(field(&report["affected"], "id"), CONSUMERS);
        assert!(all_are(&report["affected"], "explicit"));
        assert_eq!(report["affected"][2]["depth"], 2);
        assert_eq!(report["links"].as_array().unwrap().len(), 3);

        let report = impact(&project, &["--file", "src/auth.rs"]);
        assert_eq!(field(&report["affected"], "id"), CONSUMERS);
        assert!(all_are(&report["changed"], "possible"));
        assert!(all_are(&report["affected"], "possible"));
        assert_eq!(
            report["changed"][0]["reasons"],
            json!([{"kind": "code", "id": "impl:auth/fr-001#2", "file": "src/auth.rs"}])
        );
        let report = impact(&project, &["--file", AUTH, "--depth", "1"]);
        assert_eq!(field(&report["affected"], "id"), CONSUMERS[..2]);
        assert_eq!(report["truncated"], true);
    }

    #[test]
    fn do_not_follow_from_a_test() {
        let project = dependency_case("current");
        let report = impact(&project, &["--file", "tests/auth.rs"]);
        assert_eq!(field(&report["changed"], "id"), ["req:auth/fr-001#2"]);
        assert_eq!(report["affected"], json!([]));
    }

    #[test]
    fn include_the_way_through_the_design() {
        let project = dependency_case("forwarded");
        let report = impact(&project, &["--requirement", "auth/fr-001"]);
        let ids = field(&report["affected"], "id");
        assert!(ids.contains(&"dsn:permissions/fr-003#1"), "{report:#}");
        assert!(ids.contains(&"req:permissions/fr-003#1"), "{report:#}");
    }
}

// [test:impact/fr-003#1]
mod since_a_base {
    use super::*;

    #[test]
    fn consumers_are_found_although_their_references_match() {
        let project = repository("current");
        for file in [AUTH, "src/auth.rs", "tests/auth.rs"] {
            edit(&project, file, "auth/fr-001#2", "auth/fr-001#3");
        }
        let report = impact(&project, &["--base", "main"]);
        assert_eq!(field(&report["changed"], "id"), ["req:auth/fr-001#3"]);
        assert_eq!(report["changed"][0]["basis"], "explicit");
        let definition = json!({"kind": "definition", "change": "revised"});
        assert_eq!(report["changed"][0]["reasons"][0], definition);
        assert_eq!(field(&report["affected"], "id"), CONSUMERS);
        assert!(all_are(&report["affected"], "explicit"));
        let resolutions = field(&report["links"], "resolution");
        let expected = ["matched", "revision-mismatch", "matched"];
        assert_eq!(resolutions, expected, "{report:#}");
        assert_eq!(report["removed_links"], json!([]));
    }

    #[test]
    fn a_change_of_the_code_alone_is_only_a_hint() {
        let project = repository("current");
        project.write(
            "src/auth.rs",
            tag("impl:auth/fr-001#2") + "fn session() {}\n",
        );
        let report = impact(&project, &["--base", "main"]);
        assert!(all_are(&report["affected"], "possible"));
        assert_eq!(field(&report["affected"], "id"), CONSUMERS);
    }

    #[test]
    fn a_consumer_stays_affected_if_its_test_changes_too() {
        let project = repository("current");
        project.write(
            "src/auth.rs",
            tag("impl:auth/fr-001#2") + "fn session() {}\n",
        );
        let test = tag("test:permissions/fr-003#1") + "fn roles() {}\n";
        project.write("tests/permissions.rs", test);
        let report = impact(&project, &["--base", "main"]);
        let changed = field(&report["changed"], "id");
        assert_eq!(changed, ["req:auth/fr-001#2", "req:permissions/fr-003#1"]);
        assert_eq!(field(&report["affected"], "id"), CONSUMERS);
    }

    #[test]
    fn what_only_the_base_has_is_marked() {
        let project = repository("current");
        for file in [AUTH, "src/auth.rs", "tests/auth.rs"] {
            std::fs::remove_file(project.path().join(file)).unwrap();
        }
        // one consumer gives up the reference, the other one keeps it
        edit(
            &project,
            "specs/003-billing/spec.md",
            ", req:auth/fr-001#2",
            "",
        );
        let report = impact(&project, &["--base", "main"]);
        let changed = report["changed"].as_array().unwrap();
        let auth = changed
            .iter()
            .find(|item| item["id"] == "req:auth/fr-001#2");
        assert_eq!(auth.unwrap()["removed"], true, "{report:#}");
        let removed = &report["removed_links"];
        assert_eq!(field(removed, "from"), ["req:billing/fr-008#1"]);
        assert_eq!(field(removed, "reference"), ["req:auth/fr-001#2"]);
        let affected = field(&report["affected"], "id");
        assert_eq!(affected, [CONSUMERS[1], CONSUMERS[2]], "{report:#}");
        let result = project.run(&["impact", "--base", "main"]);
        assert!(
            result.stdout().contains("removed since the base"),
            "{result}"
        );
    }

    #[test]
    fn a_removed_implementation_has_an_effect() {
        let project = repository("current");
        project.write("src/auth.rs", "");
        let report = impact(&project, &["--base", "main"]);
        let reasons = &report["changed"][0]["reasons"];
        assert_eq!(field(reasons, "kind"), ["removed-evidence"]);
        assert_eq!(field(&report["affected"], "id"), CONSUMERS);
        assert_eq!(report["untraced_files"], json!([]));
    }
}

// [test:impact/fr-004#1]
#[test]
fn tests_of_changed_and_affected_requirements_are_kept_apart() {
    let project = dependency_case("current");
    let report = impact(&project, &["--requirement", "permissions/fr-003"]);
    let tests = report["tests"].as_array().unwrap().iter();
    let tests = tests.map(|test| (test["id"].as_str().unwrap(), test["direct"].clone()));
    let expected = [
        ("test:billing/fr-007#1", json!(false)),
        ("test:permissions/fr-003#1", json!(true)),
    ];
    assert_eq!(tests.collect::<Vec<_>>(), expected);
    let requirements = &report["tests"][0]["requirements"];
    assert_eq!(requirements, &json!(["req:billing/fr-007#1"]));
}

// [test:impact/fr-005#1]
#[test]
fn features_and_files_without_a_tag_are_named() {
    let project = repository("current");
    let report = impact(&project, &["--requirement", "auth/fr-001"]);
    assert_eq!(
        report["features"],
        json!([
            {"feature": "auth", "changed": 1, "affected": 0},
            {"feature": "billing", "changed": 0, "affected": 2},
            {"feature": "permissions", "changed": 0, "affected": 1},
        ])
    );
    project.write("src/other.rs", "fn main() {}\n");
    project.write("notes.md", "Some notes.\n");
    for args in [["--file", "src/other.rs"], ["--base", "main"]] {
        let report = impact(&project, &args);
        assert_eq!(report["untraced_files"], json!(["src/other.rs"]));
        assert_eq!(report["changed"], json!([]));
    }
}

// [test:impact/fr-006#1]
#[test]
fn the_answer_is_advice_and_always_the_same() {
    // the trace has defects, which are not the question
    let project = repository("raised");
    project.run(&["trace"]).assert_code(1);
    edit(&project, AUTH, "keep a session", "keep two sessions");
    let status = git(&project, &["status", "--porcelain"]);
    for args in [
        &["impact", "--base", "main"][..],
        &["impact", "--base", "main", "--json"],
        &["impact", "--requirement", "auth/fr-001"],
    ] {
        let first = project.run(args);
        first.assert_code(0);
        assert_eq!(project.run(args).stdout(), first.stdout());
    }
    let after = git(&project, &["status", "--porcelain"]);
    assert_eq!(after.stdout(), status.stdout());
    let text = project.run(&["impact", "--base", "main"]);
    for part in [
        "definition: edited at the same revision",
        "Affected, by explicit links",
        "available #3",
        "Tests of affected requirements",
        "This is advice",
    ] {
        assert!(text.stdout().contains(part), "{part} is missing\n{text}");
    }
}
