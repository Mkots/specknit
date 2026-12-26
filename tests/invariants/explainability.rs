//! Every result has a reason and a source.

use serde_json::Value;

use crate::common::Sandbox;
use crate::common::example::edit;
use crate::common::workspace::{HELPER, PACKAGES, affected, code_file, gate, result, workspace};
use crate::support::broken;

fn list<'a>(value: &'a Value, name: &str) -> &'a Vec<Value> {
    value[name].as_array().expect("it is a list")
}

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or_default()
}

/// Every reason that the report owes its reader is there.
#[track_caller]
fn assert_explained(project: &Sandbox, report: &Value) {
    let findings = list(report, "findings");
    assert_eq!(
        findings.is_empty(),
        report["verdict"] == "pass",
        "{report:#}"
    );
    for finding in findings {
        let (check, reason) = text(finding, "code").split_once('.').expect("it is a code");
        assert!(!check.is_empty() && !reason.is_empty(), "{finding:#}");
        assert!(!text(finding, "message").trim().is_empty(), "{finding:#}");
        let file = text(finding, "file");
        let named = !file.is_empty() || text(finding, "message").contains('/');
        assert!(named, "no source: {finding:#}");
    }
    for requirement in list(report, "requirements") {
        for (check, state) in requirement["checks"].as_object().unwrap() {
            if !["fail", "error"].contains(&text(state, "state")) {
                continue;
            }
            let explains = |finding: &&Value| {
                let about = &finding["requirement"];
                about.is_null() || *about == requirement["id"]
            };
            let found = findings.iter().find(explains);
            assert!(found.is_some(), "{check} of {requirement:#}");
        }
    }
    // The text is for people and leaves no finding out.
    let shown = project.run(&["gate"]);
    if report["scope"]["requested"] == "full" {
        for finding in findings {
            let message = text(finding, "message").lines().next().unwrap();
            assert!(
                shown.stdout().contains(message),
                "{message} is not in\n{shown}"
            );
        }
    }
}

#[test]
fn a_verdict_names_what_led_to_it() {
    let project = workspace();
    assert_explained(&project, &gate(&project, &[]));

    let project = broken();
    for status in ["passed", "failed", "skipped", "not-run"] {
        result(&project, "gift", status);
        assert_explained(&project, &gate(&project, &[]));
        assert_explained(&project, &affected(&project));
    }
    for file in [
        "specs/001-cart/scenarios.md",
        "specs/001-cart/edges.md",
        "specs/001-cart/reviews.json",
        "specs/001-cart/spec.md",
        ".specknit/results/cart.json",
        "specknit.toml",
    ] {
        project.write(file, b"\xff");
        let report = gate(&project, &[]);
        assert_eq!(report["verdict"], "error", "{file}");
        assert_explained(&project, &report);
    }
}

/// The way of a reason starts at the requirement or its files, and ends at the
/// change.
#[test]
fn a_selection_says_how_the_change_leads_there() {
    let project = workspace();
    edit(&project, HELPER, "toBe(1)", "toEqual(1)");
    edit(&project, &code_file("lone"), "=> 1", "=> 2 - 1");
    let report = affected(&project);
    assert_eq!(list(&report, "requirements").len(), PACKAGES.len());
    let ends = [
        HELPER.to_string(),
        code_file("lone"),
        "@x/testing".to_string(),
        "@x/lone".to_string(),
        "req:lone/fr-001#1".to_string(),
    ];
    for requirement in list(&report, "requirements") {
        let reasons = list(requirement, "selected_by");
        assert!(!reasons.is_empty(), "{requirement:#}");
        for reason in reasons {
            let end = list(reason, "way").last().and_then(Value::as_str);
            let end = end.expect("the way is not empty");
            assert!(ends.iter().any(|known| known == end), "{reason:#}");
        }
    }
}
