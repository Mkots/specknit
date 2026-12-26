//! `specknit scenarios`, tried on a checkout across three packages.

mod common;

use common::example::{after_the_sources, edit};
use common::report::Report;
use common::workspace::{code_file, spec, test_file, workspace};
use common::{Sandbox, tag};
use jiff::{SignedDuration, Timestamp};
use serde_json::{Value, json};

const SPEC: &str = "specs/001-checkout/spec.md";
const SCENARIOS: &str = "specs/001-checkout/scenarios.md";

/// The API declines a card, the shared UI says so, and a browser test covers
/// the accepted payment only.
fn checkout() -> Sandbox {
    let project = Sandbox::initialized();
    project.write(".gitignore", ".specknit/\n");
    project.write(
        SPEC,
        "# Feature Specification: Checkout\n\n\
         #### FR-001: Pay\n\n`req:checkout/fr-001#1`\n\nA visitor MUST be able to pay by card.\n\n\
         Needs: impl, test, test:checkout/fr-001-page\n\n\
         #### FR-002: Declined payment\n\n`req:checkout/fr-002#1`\n\nThe page MUST say that a card was declined.\n\n\
         Needs: impl, test, test:checkout/fr-002-page\n\n\
         #### FR-003: Receipt\n\n`req:checkout/fr-003#1`\n\nThe visitor MUST get a receipt.\n\n\
         Needs: impl\n",
    );
    project.write("specs/001-checkout/contracts/payments.md", "# Payments\n");
    project.write(
        SCENARIOS,
        "# Scenarios: Checkout\n\n\
         | Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |\n\
         |---|---|---|---|---|---|---|---|\n\
         | The payment is accepted | success | yes | FR-001 | contracts/payments.md | test:checkout/fr-001, test:checkout/fr-001-page | desktop | yes, Ada |\n\
         | The card is declined | validation | yes | FR-002 | contracts/payments.md | test:checkout/fr-002, test:checkout/fr-002-page | | no |\n\
         | There is nothing to pay | empty | no | | | | | no |\n",
    );
    // written out whole, the tags would be items of this repository
    let tag = |kind: &str, name: &str| format!("// [{kind}:checkout/{name}#1]\n");
    project.write(
        "packages/api/src/pay.ts",
        tag("impl", "fr-001")
            + "export const pay = 1;\n"
            + &tag("impl", "fr-003")
            + "export const receipt = 1;\n",
    );
    project.write(
        "packages/ui/src/declined.ts",
        tag("impl", "fr-002") + "export const declined = 1;\n",
    );
    project.write(
        "packages/api/src/pay.test.ts",
        "import { test } from \"vitest\";\n".to_string()
            + &tag("test", "fr-001")
            + "test(\"accepts\", () => {});\n"
            + &tag("test", "fr-002")
            + "test(\"declines\", () => {});\n",
    );
    project.write(
        "e2e/tests/checkout.spec.ts",
        "import { test } from \"@playwright/test\";\n".to_string()
            + &tag("test", "fr-001-page")
            + "test(\"pays\", async () => {});\n",
    );
    vitest(&project, after_the_sources());
    playwright(&project, &[("desktop", "passed")]);
    project
}

fn vitest(project: &Sandbox, started: Timestamp) {
    Report::new("vitest", "api", "packages/api")
        .started(started)
        .test(project, "src/pay.test.ts", "accepts", "passed")
        .test(project, "src/pay.test.ts", "declines", "passed")
        .write(project);
}

/// The payment in each browser project, with its status.
fn playwright(project: &Sandbox, runs: &[(&str, &str)]) {
    let report = Report::new("playwright", "e2e", "e2e");
    let add = |report: Report, (name, status): &(&str, &str)| {
        report.test_in(project, "tests/checkout.spec.ts", "pays", name, status)
    };
    runs.iter().fold(report, add).write(project);
}

#[track_caller]
fn scenarios(project: &Sandbox, code: i32) -> Value {
    let args = ["scenarios", "--feature", "checkout", "--json"];
    let from_root = project.run(&args).assert_code(code).json();
    let from_package = project.run_in("packages/api", &args);
    assert_eq!(from_package.assert_code(code).json(), from_root);
    from_root
}

// [test:scenarios/fr-001#1]
#[test]
fn the_document_is_created_once_from_the_template() {
    let project = Sandbox::initialized();
    project.write("specs/001-shop/spec.md", "# Feature Specification: Shop\n");
    let setup = ["scenarios", "setup", "--feature", "shop", "--json"];
    let report = project.run(&setup).assert_code(0).json();
    assert_eq!(report["created"], true);
    assert_eq!(report["artifacts"], json!(["spec.md", "scenarios.md"]));
    let file = "specs/001-shop/scenarios.md";
    let text = project.read(file);
    assert!(text.starts_with("# Scenarios: Shop\n"), "{text}");
    let kinds = [
        "success",
        "empty",
        "loading",
        "validation",
        "authorization",
        "keyboard",
        "mobile",
    ];
    for kind in kinds {
        assert!(text.contains(&format!("| {kind} | ? |")), "{kind}");
    }
    project.write(file, text.replace("Shop", "My shop"));
    assert_eq!(project.run(&setup).assert_code(0).json()["created"], false);
    assert!(project.read(file).starts_with("# Scenarios: My shop\n"));

    // the template is no source of findings, and nothing in it is decided
    let lint = project.run(&["lint", "--json"]).json();
    assert!(!lint.to_string().contains("scenarios.md"), "{lint:#}");
    let report = project.run(&["scenarios", "--feature", "shop", "--json"]);
    assert_eq!(
        report.assert_code(1).json()["summary"],
        json!({"undecided": 7})
    );
}

// [test:scenarios/fr-002#1]
#[test]
fn a_missing_or_broken_table_is_an_error() {
    let project = checkout();
    project.write(SCENARIOS, "Nothing.\n");
    let result = project.run(&["scenarios", "--feature", "checkout"]);
    assert!(
        result.assert_code(2).stderr().contains("no table"),
        "{result}"
    );
    std::fs::remove_file(project.path().join(SCENARIOS)).unwrap();
    let result = project.run(&["scenarios", "--feature", "checkout"]);
    let message = result.assert_code(2).stderr();
    assert!(message.contains("specknit scenarios setup"), "{result}");
}

// [test:scenarios/fr-003#1]
#[test]
fn an_outcome_is_linked_across_the_packages() {
    let report = scenarios(&checkout(), 1);
    let accepted = &report["scenarios"][0];
    assert_eq!(accepted["requirement"]["id"], "req:checkout/fr-001#1");
    assert_eq!(accepted["contract"], "contracts/payments.md");
    assert_eq!(
        accepted["implementation"][0]["file"],
        "packages/api/src/pay.ts"
    );
    let files: Vec<_> = accepted["tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| &t["file"])
        .collect();
    assert_eq!(
        files,
        ["packages/api/src/pay.test.ts", "e2e/tests/checkout.spec.ts"]
    );
    let without: Vec<_> = report["without_scenario"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["id"])
        .collect();
    assert_eq!(without, ["req:checkout/fr-003#1"]);
}

// [test:scenarios/fr-004#3]
mod the_evidence {
    use super::*;

    #[test]
    fn of_the_happy_path_leaves_the_decline_open() {
        let project = checkout();
        let report = scenarios(&project, 1);
        assert_eq!(report["scenarios"][0]["evidence"], "passed");
        let declined = &report["scenarios"][1];
        assert_eq!(declined["evidence"], "open");
        assert_eq!(declined["tests"][0]["state"], "passed");
        let notes = json!(["test:checkout/fr-002-page does not exist"]);
        assert_eq!(declined["notes"], notes);
        assert_eq!(report["scenarios"][2]["evidence"], "not-applicable");
    }

    #[test]
    fn has_to_be_current() {
        let project = checkout();
        vitest(&project, Timestamp::now() - SignedDuration::from_hours(1));
        let report = scenarios(&project, 1);
        let accepted = &report["scenarios"][0];
        assert_eq!(accepted["notes"], json!(["test:checkout/fr-001: outdated"]));

        let project = checkout();
        edit(
            &project,
            SPEC,
            "`req:checkout/fr-001#1`",
            "`req:checkout/fr-001#2`",
        );
        let accepted = &scenarios(&project, 1)["scenarios"][0];
        assert_eq!(accepted["evidence"], "open");
        let note = "test:checkout/fr-001 was made for another revision";
        assert_eq!(accepted["notes"][0], note);
    }

    /// A second test with the tag of the package `lone`, in a file before or
    /// after the first one. Returns the first scenario and edge case.
    fn with_a_second_test(file: &str, old: bool, states: [&str; 2]) -> (Value, Value) {
        let project = workspace();
        if old {
            // gift relies on the revision
            edit(&project, &spec("gift"), ", req:lone/fr-001#1", "");
            for file in [spec("lone"), code_file("lone"), test_file("lone")] {
                edit(&project, &file, "lone/fr-001#1", "lone/fr-001#2");
            }
        }
        let test = tag("test:lone/fr-001#1") + "test('other', () => {});\n";
        let import = "import { test } from 'vitest';\n";
        project.write(format!("packages/lone/{file}"), format!("{import}{test}"));
        Report::new("vitest", "lone", "packages/lone")
            .test(&project, "lone.test.ts", "lone", states[0])
            .test(&project, file, "other", states[1])
            .write(&project);
        let scenarios = project.run(&["scenarios", "--feature", "lone", "--json"]);
        let edges = project.run(&["edges", "--feature", "lone", "--json"]);
        let text = project.run(&["edges", "--feature", "lone"]);
        for file in ["lone.test.ts:", &format!("{file}:")] {
            assert!(text.stdout().contains(file), "{text}");
        }
        assert_ne!(project.run(&["gate"]).code(), 0);
        let matrix = project.run(&["matrix", "--json"]).json();
        let mut rows = matrix["rows"].as_array().unwrap().iter();
        let row = rows.find(|row| row["id"].as_str().unwrap().contains(":lone/"));
        assert_ne!(row.unwrap()["gaps"], json!([]));
        let scenario = scenarios.assert_code(1).json()["scenarios"][0].clone();
        (scenario, edges.json()["cases"][0]["scenario"].clone())
    }

    #[test]
    fn comes_from_every_test_with_the_tag() {
        for states in [["passed", "failed"], ["failed", "passed"]] {
            for file in ["a.test.ts", "z.test.ts"] {
                let (scenario, edge) = with_a_second_test(file, false, states);
                for found in [&scenario, &edge] {
                    assert_eq!(found["evidence"], "open", "{file}, {states:?}");
                    let tests = found["tests"].as_array().unwrap();
                    assert_eq!(tests.len(), 2, "{tests:?}");
                    for (name, state) in [("lone.test.ts", states[0]), (file, states[1])] {
                        let mut tests = tests.iter();
                        let test =
                            tests.find(|test| test["file"].as_str().unwrap().ends_with(name));
                        assert_eq!(test.unwrap()["state"], state, "{file}, {name}");
                    }
                }
                let notes = scenario["notes"].as_array().unwrap();
                let failed = if states[0] == "failed" {
                    "lone.test.ts"
                } else {
                    file
                };
                let note = notes[0].as_str().unwrap();
                assert!(
                    note.contains(failed) && note.ends_with("failed"),
                    "{notes:?}"
                );
            }
        }
    }

    #[test]
    fn does_not_come_from_a_test_for_another_revision() {
        for states in [
            ["passed", "failed"],
            ["failed", "passed"],
            ["passed", "passed"],
        ] {
            for file in ["a.test.ts", "z.test.ts"] {
                let (scenario, edge) = with_a_second_test(file, true, states);
                for found in [&scenario, &edge] {
                    assert_eq!(found["evidence"], "open");
                    let tests = found["tests"].as_array().unwrap();
                    let (old, now): (Vec<_>, Vec<_>) =
                        tests.iter().partition(|test| test["outdated"] == true);
                    assert_eq!((old.len(), now.len()), (1, 1), "{tests:?}");
                    assert!(old[0]["file"].as_str().unwrap().ends_with(file));
                    assert_eq!(old[0]["state"], Value::Null);
                    assert_eq!(now[0]["state"], states[0]);
                }
                let notes = scenario["notes"].to_string();
                assert!(
                    notes.contains(&format!("{file}:2) was made for another revision")),
                    "{notes}"
                );
            }
        }
    }

    #[test]
    fn is_unclear_if_the_table_does_not_fit_the_spec() {
        for (from, to, note) in [
            (
                "| FR-001 |",
                "| FR-009 |",
                "the requirement FR-009 does not exist",
            ),
            ("| FR-001 |", "| |", "it names no requirement"),
            (
                "| FR-001 | contracts/payments.md |",
                "| FR-001 | contracts/none.md |",
                "the contract contracts/none.md does not exist",
            ),
            (
                "| FR-001 |",
                "| FR-003 |",
                "req:checkout/fr-003#1 does not need test:checkout/fr-001",
            ),
        ] {
            let project = checkout();
            edit(&project, SCENARIOS, from, to);
            let accepted = &scenarios(&project, 1)["scenarios"][0];
            assert_eq!(accepted["evidence"], "unclear", "{to}");
            assert_eq!(accepted["notes"][0], note);
        }
    }

    #[test]
    fn is_unclear_if_one_test_stands_for_two_outcomes() {
        let project = checkout();
        let line =
            "| It is fast | loading | yes | FR-001 | | test:checkout/fr-001 | desktop | no |\n";
        let text = project.read(SCENARIOS) + line;
        project.write(SCENARIOS, text);
        edit(&project, SCENARIOS, "| desktop |", "| |");
        let fast = &scenarios(&project, 1)["scenarios"][3];
        assert_eq!(fast["evidence"], "unclear");
        let note = fast["notes"][0].as_str().unwrap();
        assert!(note.contains("also stands for \"The payment is accepted\""));
    }
}

// [test:scenarios/fr-005#3]
mod the_projects {
    use super::*;

    fn accepted(project: &Sandbox) -> Value {
        scenarios(project, 1)["scenarios"][0].clone()
    }

    #[test]
    fn that_the_scenario_names_are_the_only_ones_that_count() {
        let project = checkout();
        for on_phone in ["skipped", "failed"] {
            playwright(&project, &[("desktop", "passed"), ("phone", on_phone)]);
            let accepted = accepted(&project);
            assert_eq!(accepted["evidence"], "passed", "{accepted:#}");
            assert_eq!(accepted["tests"][1]["state"], "passed");
            assert_eq!(accepted["notes"], json!([]));
        }
        // a result elsewhere is none
        playwright(&project, &[("phone", "passed")]);
        let accepted = accepted(&project);
        assert_eq!(accepted["evidence"], "open");
        assert_eq!(accepted["tests"][1]["state"], "no-result");
        let notes = json!([
            "test:checkout/fr-001-page: no result in desktop",
            "no result for the project desktop",
        ]);
        assert_eq!(accepted["notes"], notes);
    }

    #[test]
    fn are_named_where_a_test_did_not_pass() {
        let project = checkout();
        edit(&project, SCENARIOS, "| desktop |", "| |");
        let runs = [
            ("desktop", "passed"),
            ("phone", "skipped"),
            ("tablet", "skipped"),
            ("tv", "failed"),
        ];
        playwright(&project, &runs);
        let accepted = accepted(&project);
        assert_eq!(accepted["evidence"], "open");
        assert_eq!(accepted["tests"][1]["state"], "failed");
        let note = "test:checkout/fr-001-page: failed in tv, skipped in phone, tablet";
        assert_eq!(accepted["notes"], json!([note]));
    }

    #[test]
    fn do_not_matter_for_a_runner_without_them() {
        let project = checkout();
        Report::new("vitest", "api", "packages/api")
            .test(&project, "src/pay.test.ts", "accepts", "failed")
            .test(&project, "src/pay.test.ts", "declines", "passed")
            .write(&project);
        let accepted = accepted(&project);
        assert_eq!(accepted["evidence"], "open");
        assert_eq!(accepted["notes"], json!(["test:checkout/fr-001: failed"]));
    }

    #[test]
    fn stay_visible_without_a_result() {
        let project = checkout();
        edit(&project, SCENARIOS, "| desktop |", "| desktop, phone |");
        let accepted = &scenarios(&project, 1)["scenarios"][0];
        assert_eq!(accepted["evidence"], "open");
        assert_eq!(
            accepted["notes"],
            json!(["no result for the project phone"])
        );
        assert_eq!(
            accepted["projects"],
            json!([
                {"name": "desktop", "has_result": true, "passed": true},
                {"name": "phone", "has_result": false, "passed": false},
            ])
        );
        playwright(&project, &[("desktop", "passed"), ("phone", "passed")]);
        let accepted = &scenarios(&project, 1)["scenarios"][0];
        assert_eq!(accepted["evidence"], "passed");
    }
}

// [test:scenarios/fr-006#1]
#[test]
fn passing_and_reviewed_are_two_things() {
    let project = checkout();
    let args = ["scenarios", "--feature", "checkout"];
    let result = project.run(&args);
    let text = result.assert_code(1).stdout();
    for part in [
        "✔ The payment is accepted (success): tests passed, reviewed\n",
        "✘ The card is declined (validation): open, not reviewed\n",
        "- There is nothing to pay (empty): does not apply\n",
        "    code         packages/ui/src/declined.ts:1\n",
        "  scenarios     2\n  tests passed  1\n  open          1\n",
        "  reviewed      1\n\nnot ok\n",
    ] {
        assert!(text.contains(part), "{part} missing\n{result}");
    }
    // a review does not replace a test, and a test no review
    edit(
        &project,
        SCENARIOS,
        "| | no |\n| There",
        "| | yes |\n| There",
    );
    edit(&project, SCENARIOS, "| yes, Ada |", "| no |");
    let result = project.run(&args);
    let text = result.assert_code(1).stdout();
    assert!(text.contains("accepted (success): tests passed, not reviewed\n"));
    assert!(text.contains("declined (validation): open, reviewed\n"));

    edit(&project, SCENARIOS, ", test:checkout/fr-002-page", "");
    project.run(&args).assert_code(0);
}
