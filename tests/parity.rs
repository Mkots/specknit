//! `specknit parity`: one suite that ran against two systems.

mod common;

use common::example::edit;
use common::report::Report;
use common::rewrite::{SPEC, remove, target};
use common::{CliResult, Sandbox, tag};

const TESTS: &str = "e2e/registration.spec.ts";
const BEFORE: &str = "before";
const AFTER: &str = "after";

/// Every test, with its tag and the environments that it is for.
const SUITE: [(&str, &str, &[&str]); 8] = [
    (
        "registration/fr-001#1",
        "hides disabled fields",
        &[BEFORE, AFTER],
    ),
    ("registration/fr-002#1", "wants 8 characters", &[BEFORE]),
    ("registration/fr-002#2", "wants 12 characters", &[AFTER]),
    ("registration/fr-003-absent#1", "has no fax", &[AFTER]),
    (
        "registration/fr-004#1",
        "names empty fields",
        &[BEFORE, AFTER],
    ),
    (
        "registration/fr-004-keeps-input#1",
        "keeps the input",
        &[BEFORE, AFTER],
    ),
    ("registration/fr-005#1", "takes a referral code", &[AFTER]),
    ("sign-in/fr-001#1", "signs in", &[BEFORE, AFTER]),
];

/// The target with a suite whose tests pass, apart from those in `results`
/// with a title, an environment and a status. `none` stands for no result.
fn compared(results: &[(&str, &str, &str)]) -> Sandbox {
    let project = target();
    let config = project.read("specknit.toml");
    project.write(
        "specknit.toml",
        config + "\n[[verify.reports]]\nrunner = \"specknit\"\nsource = \"e2e\"\n",
    );
    let tests = SUITE.iter().map(|(id, title, _)| {
        tag(&format!("test:{id}")) + &format!("test(\"{title}\", async ({{ page }}) => {{}});\n")
    });
    let tests: String = tests.collect();
    project.write(
        TESTS,
        format!("import {{ test }} from \"@playwright/test\";\n{tests}"),
    );
    report(&project, results).write(&project);
    project
}

fn report(project: &Sandbox, results: &[(&str, &str, &str)]) -> Report {
    let mut report = Report::new("playwright", "e2e", "e2e");
    for (_, title, environments) in SUITE {
        for environment in environments {
            let mut other = results.iter();
            let other = other.find(|(t, e, _)| *t == title && e == environment);
            let status = other.map_or("passed", |(_, _, status)| status);
            if status != "none" {
                report =
                    report.test_in(project, "registration.spec.ts", title, environment, status);
            }
        }
    }
    report
}

#[track_caller]
fn parity(project: &Sandbox, code: i32) -> CliResult {
    let result = project.run(&["parity", "original", "--json"]);
    result.assert_code(code);
    result
}

/// The verdict on the requirement that has this ID now or had it.
#[track_caller]
fn verdict(result: &CliResult, id: &str) -> String {
    let report = result.json();
    let rows = report["requirements"].as_array().unwrap();
    let is_it = |row: &&serde_json::Value| {
        let mut ids = row["ids"].as_array().unwrap().iter();
        ids.any(|other| other.as_str().unwrap().starts_with(&format!("req:{id}#")))
    };
    let row = rows
        .iter()
        .find(is_it)
        .unwrap_or_else(|| panic!("{id}: {result}"));
    row["verdict"].as_str().unwrap().to_string()
}

// [test:parity/fr-001#1]
#[test]
fn the_environments_are_projects_of_the_runner() {
    let project = compared(&[]);
    parity(&project, 0);
    let config = project.read("specknit.toml");
    for (from, to, reason) in [
        ("target = [\"after\"]", "", "name the test projects"),
        (
            "target = [\"after\"]",
            "target = [\"before\"]",
            "cannot be both",
        ),
    ] {
        project.write("specknit.toml", config.replace(from, to));
        let result = parity(&project, 2);
        assert!(result.stderr().contains(reason), "{result}");
    }
    project.run(&["parity", "unknown"]).assert_code(2);
}

// [test:parity/fr-002#1]
#[test]
fn each_side_has_its_expectations() {
    let result = parity(&compared(&[]), 0);
    assert_eq!(verdict(&result, "registration/fr-001"), "same");
    assert_eq!(verdict(&result, "registration/fr-002"), "intended");
    assert_eq!(verdict(&result, "registration/fr-005"), "intended");

    for (title, environment, id) in [
        ("hides disabled fields", AFTER, "registration/fr-001"),
        ("hides disabled fields", BEFORE, "registration/fr-001"),
        ("wants 8 characters", BEFORE, "registration/fr-002"),
        ("wants 12 characters", AFTER, "registration/fr-002"),
        ("keeps the input", AFTER, "registration/fr-004"),
        ("takes a referral code", AFTER, "registration/fr-005"),
    ] {
        let result = parity(&compared(&[(title, environment, "failed")]), 1);
        assert_eq!(verdict(&result, id), "unexpected", "{title}");
        assert_eq!(result.json()["summary"]["unexpected"], 1, "{result}");
    }
}

// [test:parity/fr-003#1]
#[test]
fn a_removal_is_shown_or_said_to_be_invisible() {
    let id = "registration/fr-003";
    let result = parity(&compared(&[]), 0);
    assert_eq!(verdict(&result, id), "intended");
    let result = parity(&compared(&[("has no fax", AFTER, "failed")]), 1);
    assert_eq!(verdict(&result, id), "unexpected");

    let decisions = common::rewrite::DECISIONS;
    for (absence, code, expected) in [("not observable", 0, "intended"), ("", 1, "unverified")] {
        let project = compared(&[]);
        edit(
            &project,
            decisions,
            "registration/fr-003-absent |",
            &format!("{absence} |"),
        );
        let result = parity(&project, code);
        assert_eq!(verdict(&result, id), expected);
    }
}

// [test:parity/fr-004#1]
mod missing_evidence {
    use super::*;

    #[test]
    fn is_never_a_pass() {
        for status in ["none", "skipped", "not-run"] {
            for (title, environment, id) in [
                ("wants 12 characters", AFTER, "registration/fr-002"),
                ("hides disabled fields", BEFORE, "registration/fr-001"),
                ("keeps the input", AFTER, "registration/fr-004"),
                ("has no fax", AFTER, "registration/fr-003"),
            ] {
                let result = parity(&compared(&[(title, environment, status)]), 1);
                assert_eq!(verdict(&result, id), "unverified", "{title} {status}");
            }
        }
    }

    #[test]
    fn outdated_results_do_not_count() {
        let project = compared(&[]);
        let long_ago = "2020-01-01T00:00:00Z".parse().unwrap();
        report(&project, &[]).started(long_ago).write(&project);
        let result = parity(&project, 1);
        assert_eq!(result.json()["summary"]["unverified"], 6, "{result}");
    }

    #[test]
    fn an_error_of_the_whole_run_concerns_both_sides() {
        let project = compared(&[]);
        report(&project, &[])
            .with("errors", serde_json::json!([{ "message": "no memory" }]))
            .with("status", "failed")
            .write(&project);
        let result = parity(&project, 1);
        assert_eq!(result.json()["summary"]["unverified"], 6, "{result}");
        assert!(result.stdout().contains("no memory"), "{result}");
    }

    #[test]
    fn a_filtered_run_does_not_know_all_cases() {
        let project = compared(&[]);
        let (one, table) = (
            "test(\"hides disabled fields\", async",
            "for (const field of FIELDS) test(\"hides disabled fields\" + field, async",
        );
        edit(&project, TESTS, one, table);
        let run = |scope: &str| {
            let mut run = report(
                &project,
                &[
                    ("hides disabled fields", BEFORE, "none"),
                    ("hides disabled fields", AFTER, "none"),
                ],
            );
            run = run.with("scope", scope);
            for environment in [BEFORE, AFTER] {
                run = run.test_in(
                    &project,
                    "registration.spec.ts",
                    "hides disabled fields",
                    environment,
                    "passed",
                );
            }
            run.write(&project);
        };
        run("full");
        parity(&project, 0);
        run("filtered");
        let result = parity(&project, 1);
        assert_eq!(verdict(&result, "registration/fr-001"), "unverified");
        assert!(result.stdout().contains("how many cases"), "{result}");
    }

    #[test]
    fn an_absent_report_is_no_verdict() {
        let project = compared(&[]);
        std::fs::remove_dir_all(project.path().join(".specknit")).unwrap();
        let result = parity(&project, 2);
        assert!(
            !result.json()["unusable_reports"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }
}

// [test:parity/fr-005#1]
#[test]
fn the_report_tells_the_reasons_apart() {
    let project = compared(&[
        ("hides disabled fields", AFTER, "failed"),
        ("signs in", AFTER, "skipped"),
    ]);
    remove(&project, 4);
    // the requirement that relied on it
    edit(
        &project,
        "specs/002-sign-in/spec.md",
        ", req:registration/fr-004#*",
        "",
    );
    report(
        &project,
        &[
            ("hides disabled fields", AFTER, "failed"),
            ("signs in", AFTER, "skipped"),
        ],
    )
    .write(&project);
    let result = parity(&project, 1);
    let report = result.json();
    let summary = &report["summary"];
    for (verdict, count) in [
        ("unexpected", 1),
        ("missing-decision", 1),
        ("unverified", 1),
        ("intended", 3),
        ("same", 0),
    ] {
        assert_eq!(summary[verdict], count, "{verdict}: {result}");
    }
    let text = project.run(&["parity", "original"]);
    for part in [
        "Baseline original in before, target in after",
        "target: test:registration/fr-001#1: failed in after",
        "it is gone without a decision",
        "target: test:sign-in/fr-001#1: skipped in after",
        "removed: Nobody sends a fax",
    ] {
        assert!(text.stdout().contains(part), "{part}: {text}");
    }
    assert!(project.read(SPEC).contains("fr-001"));
    // the gate looks at the target only and knows nothing of the comparison
    let gate = project.run(&["gate", "--json"]);
    assert!(!gate.stdout().contains("missing-decision"), "{gate}");
}
