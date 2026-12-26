//! Results and reviews count only for what they are about.

use serde_json::{Value, json};

use crate::common::Sandbox;
use crate::common::example::{commit, edit, git};
use crate::common::report::Report;
use crate::common::review::approve;
use crate::common::workspace::{HELPER, affected, code_file, gate, result, workspace};
use crate::support::codes;

const REPORT: &str = ".specknit/results/cart.json";

fn change_report(project: &Sandbox, changes: &[(&str, Value)]) {
    let mut report: Value = serde_json::from_str(&project.read(REPORT)).unwrap();
    for (pointer, value) in changes {
        *report.pointer_mut(pointer).expect("the field exists") = value.clone();
    }
    project.write(REPORT, report.to_string());
}

/// The state of the tests of a requirement.
#[track_caller]
fn state_of_tests<'a>(report: &'a Value, id: &str) -> &'a Value {
    let requirements = report["requirements"].as_array().unwrap();
    let found = requirements.iter().find(|found| found["id"] == id);
    &found.expect("it is evaluated")["checks"]["tests"]["state"]
}

#[test]
fn a_run_that_proves_less_than_it_seems_does_not_count() {
    let attacks: [(&str, &[(&str, Value)]); 9] = [
        (
            "before the last change",
            &[("/startedAt", json!("2020-01-01T00:00:00Z"))],
        ),
        ("a part of the tests", &[("/scope", json!("partial"))]),
        ("interrupted", &[("/complete", json!(false))]),
        ("one of two shards", &[("/shard/total", json!(2))]),
        ("of another run", &[("/runId", json!("another"))]),
        ("without the test", &[("/tests", json!([]))]),
        (
            "expected to fail",
            &[
                ("/tests/0/status", json!("failed")),
                ("/tests/0/expectedStatus", json!("failed")),
                ("/tests/0/attempts/0/status", json!("failed")),
            ],
        ),
        (
            "skipped",
            &[
                ("/tests/0/status", json!("skipped")),
                ("/tests/0/expectedStatus", json!("skipped")),
                ("/tests/0/attempts", json!([])),
            ],
        ),
        ("of another test", &[("/tests/0/line", json!(1))]),
    ];
    let project = workspace();
    for (name, changes) in attacks {
        change_report(&project, changes);
        let report = gate(&project, &[]);
        assert_ne!(report["verdict"], "pass", "{name}");
        assert_ne!(project.run(&["verify"]).code(), 0, "{name}");
        result(&project, "cart", "passed");
        assert_eq!(gate(&project, &[])["verdict"], "pass", "after {name}");
    }
}

/// Issue 99: each shard on its own is newer than the sources.
#[test]
fn shards_of_different_commits_are_no_result() {
    let project = workspace();
    let report = project.read(REPORT);
    let shard = |index: usize, commit: Option<&str>| {
        let mut shard: Value = serde_json::from_str(&report).unwrap();
        shard["shard"] = json!({ "index": index, "total": 2 });
        if index == 2 {
            shard["tests"] = json!([]);
        }
        if let Some(commit) = commit {
            shard["commit"] = commit.repeat(40).into();
        }
        project.write(
            format!(".specknit/results/cart-{index}.json"),
            shard.to_string(),
        );
    };
    std::fs::remove_file(project.path().join(REPORT)).unwrap();
    for (first, second, is_one_state) in [
        (Some("a"), Some("a"), true),
        (None, None, true),
        (Some("a"), Some("b"), false),
        (Some("a"), None, false),
        (None, Some("b"), false),
    ] {
        shard(1, first);
        shard(2, second);
        let expected = if is_one_state { "pass" } else { "error" };
        let verdict = &gate(&project, &[])["verdict"];
        assert_eq!(verdict, expected, "{first:?} and {second:?}");
        let code = if is_one_state { 0 } else { 2 };
        project.run(&["verify"]).assert_code(code);
    }
}

/// The commit in a report lets it count in a checkout, whose files are all
/// new, but not for a change on top.
#[test]
fn a_result_of_a_commit_does_not_count_for_a_change_on_top() {
    let project = workspace();
    let head = git(&project, &["rev-parse", "HEAD"]);
    let head = head.stdout().trim();
    let old = json!("2020-01-01T00:00:00Z");
    let file = "cart.test.ts";
    Report::new("vitest", "cart", "packages/cart")
        .test(&project, file, "cart", "passed")
        .with("commit", head)
        .with("startedAt", old)
        .write(&project);
    assert_eq!(gate(&project, &[])["verdict"], "pass");
    edit(&project, &code_file("cart"), "=> 1", "=> 2");
    for change in ["uncommitted", "committed"] {
        if change == "committed" {
            commit(&project);
        }
        for report in [gate(&project, &[]), affected(&project)] {
            assert!(codes(&report).contains(&"tests.outdated"), "{change}");
            let state = state_of_tests(&report, "req:cart/fr-001#1");
            assert_eq!(state, "fail", "{change}");
        }
    }
}

#[test]
fn a_weaker_assertion_in_a_shared_helper_makes_every_review_stale() {
    let project = workspace();
    edit(&project, HELPER, "toBe(1)", "toBeTruthy()");
    // The tests ran again and passed, which says nothing about the assertion.
    for package in ["cart", "shop"] {
        result(&project, package, "passed");
    }
    for report in [gate(&project, &[]), affected(&project)] {
        assert_eq!(report["verdict"], "fail");
        assert_eq!(codes(&report), ["review.stale", "review.stale"]);
        for finding in report["findings"].as_array().unwrap() {
            assert!(finding.to_string().contains(HELPER), "{finding:#}");
        }
    }
}

#[test]
fn a_project_of_playwright_that_did_not_run_is_missed() {
    let project = workspace();
    edit(
        &project,
        "specs/001-cart/scenarios.md",
        "| | no |",
        "| desktop, phone | no |",
    );
    let run = |projects: &[&str]| {
        let mut report = Report::new("playwright", "cart", "packages/cart");
        for name in projects {
            report = report.test_in(&project, "cart.test.ts", "cart", name, "passed");
        }
        report.write(&project);
    };
    run(&["desktop", "phone"]);
    approve(&project, "cart", "cart works");
    assert_eq!(gate(&project, &[])["verdict"], "pass");
    for projects in [&["desktop"][..], &["phone"], &["desktop", "tablet"]] {
        run(projects);
        for report in [gate(&project, &[]), affected(&project)] {
            assert_eq!(report["verdict"], "fail", "{projects:?}");
            assert_eq!(codes(&report), ["scenarios.open"], "{projects:?}");
        }
    }
}
