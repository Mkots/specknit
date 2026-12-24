//! `specknit edges`, tried on the withdrawals of issue 57.

mod common;

use common::example::{after_the_sources, edit};
use common::{Sandbox, field, items, tag};
use serde_json::{Value, json};

const SPEC: &str = "specs/001-withdrawals/spec.md";
const EDGES: &str = "specs/001-withdrawals/edges.md";
const SCENARIOS: &str = "specs/001-withdrawals/scenarios.md";
const TASKS: &str = "specs/001-withdrawals/tasks.md";
const RESULTS: &str = "reports/vitest.json";
const HEADER: &str = "| Case | Requirement | Decision | Expected | Source | Reason | Decided by | Checked against |\n\
                      |---|---|---|---|---|---|---|---|\n";
const CENTS: &str = "Withdraw $10.001";
const TWICE: &str = "Submit the same withdrawal twice";

/// $10 has a scenario and a test that passes.
fn withdrawals() -> Sandbox {
    let project = Sandbox::initialized();
    project.write(
        "specknit.toml",
        format!("[[verify.reports]]\nrunner = \"vitest\"\nresults = \"{RESULTS}\"\n"),
    );
    project.write(".gitignore", "reports/\n");
    project.write(
        SPEC,
        "# Feature Specification: Withdrawals\n\n\
         #### FR-001: Minimum\n\n`req:withdrawals/fr-001#1`\n\n\
         A customer MUST be able to withdraw $10 or more when the funds suffice.\n\n\
         Needs: impl, test\n\n\
         #### FR-002: Receipt\n\n`req:withdrawals/fr-002#1`\n\nThe customer MUST get a receipt.\n\n\
         Needs: impl\n",
    );
    project.write(
        SCENARIOS,
        "# Scenarios: Withdrawals\n\n\
         | Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |\n\
         |---|---|---|---|---|---|---|---|\n\
         | Withdraw $10 | boundary | yes | FR-001 | | test:withdrawals/fr-001 | | yes, Ada |\n\
         | Nothing on a small screen | mobile | ? | | | | | no |\n",
    );
    project.write(
        "src/withdraw.ts",
        tag("impl:withdrawals/fr-001#1")
            + "export const withdraw = 1;\n"
            + &tag("impl:withdrawals/fr-002#1")
            + "export const receipt = 1;\n",
    );
    project.write(
        "src/withdraw.test.ts",
        "import { test } from \"vitest\";\n".to_string()
            + &tag("test:withdrawals/fr-001#1")
            + "test(\"ten\", () => {});\n",
    );
    results(&project, "passed");
    project
}

fn results(project: &Sandbox, status: &str) {
    let report = json!({
        "startTime": after_the_sources().as_millisecond(),
        "testResults": [{
            "name": project.path().join("src/withdraw.test.ts"),
            "status": status,
            "assertionResults": [{
                "ancestorTitles": [], "title": "ten", "fullName": "ten",
                "status": status, "failureMessages": [],
            }],
        }],
    });
    project.write(RESULTS, report.to_string());
}

#[track_caller]
fn edges(project: &Sandbox, code: i32) -> Value {
    let args = ["edges", "--feature", "withdrawals", "--json"];
    project.run(&args).assert_code(code).json()
}

fn fingerprint(project: &Sandbox) -> String {
    let report = project.run(&["edges", "--feature", "withdrawals", "--json"]);
    let requirement = &report.json()["requirements"][0];
    requirement["fingerprint"].as_str().unwrap().to_string()
}

/// Write `edges.md` with lines that were checked against the current text.
fn decide(project: &Sandbox, lines: &[&str]) {
    let now = fingerprint(project);
    let lines = lines.iter().map(|line| format!("| {line} | {now} |\n"));
    let table: String = lines.collect();
    project.write(EDGES, format!("# Edge cases\n\n{HEADER}{table}"));
}

const ACCEPTED: &str =
    "Withdraw $10.001 | FR-001 | accepted | rejected | spec.md#clarifications | | Ada";
const OPEN: &str =
    "Submit the same withdrawal twice | FR-001 | open | One withdrawal or two? | | | ";

/// A scenario for the fractional cents, with a test of its own.
fn add_cents(project: &Sandbox) {
    edit(
        project,
        SPEC,
        "Needs: impl, test\n",
        "Needs: impl, test, test:withdrawals/fr-001-cents\n",
    );
    let line = "| Withdraw $10.001 | precision | yes | FR-001 | | test:withdrawals/fr-001-cents | | no |\n";
    project.write(SCENARIOS, project.read(SCENARIOS) + line);
}

fn add_cents_test(project: &Sandbox) {
    let test = tag("test:withdrawals/fr-001-cents#1") + "test(\"cents\", () => {});\n";
    let tests = project.read("src/withdraw.test.ts");
    project.write("src/withdraw.test.ts", tests + &test);
}

// [test:edges/fr-003#1]
mod the_document {
    use super::*;

    #[test]
    fn is_created_once_without_cases() {
        let project = withdrawals();
        let setup = ["edges", "setup", "--feature", "withdrawals", "--json"];
        let report = project.run(&setup).assert_code(0).json();
        assert_eq!(report["created"], true);
        assert_eq!(
            report["artifacts"],
            json!(["spec.md", "edges.md", "scenarios.md"])
        );
        let text = project.read(EDGES);
        assert!(text.starts_with("# Edge cases: Withdrawals\n"), "{text}");
        assert_eq!(
            field(&edges(&project, 0)["cases"], "name"),
            ["Withdraw $10"]
        );

        project.write(EDGES, text.replace("Withdrawals", "My notes"));
        assert_eq!(project.run(&setup).assert_code(0).json()["created"], false);
        assert!(project.read(EDGES).starts_with("# Edge cases: My notes\n"));
    }

    #[test]
    fn adds_nothing_to_the_trace() {
        let project = withdrawals();
        let before = items(&project.path().join("specs"));
        decide(&project, &[ACCEPTED, OPEN]);
        assert_eq!(items(&project.path().join("specs")), before);
        project.run(&["trace"]).assert_code(0);
        project.run(&["lint"]).assert_code(0);
    }

    #[test]
    fn is_an_error_if_it_is_broken() {
        let project = withdrawals();
        for (text, message) in [
            ("Nothing.\n".to_string(), "starts with the column Case"),
            (
                "| Case | Requirement |\n|---|---|\n".to_string(),
                "line 1: the column decision is missing",
            ),
            (format!("{HEADER}| a | b |\n"), "line 3: 2 cells for 8"),
        ] {
            project.write(EDGES, text);
            let result = project.run(&["edges", "--feature", "withdrawals"]);
            let error = result.assert_code(2).stderr();
            assert!(error.contains(EDGES) && error.contains(message), "{result}");
        }
    }
}

// [test:edges/fr-004#1]
mod a_case {
    use super::*;

    /// The state and the notes of the only line in `edges.md`.
    #[track_caller]
    fn state_of(line: &str) -> (String, String) {
        let project = withdrawals();
        decide(&project, &[line]);
        let report = edges(&project, i32::from(!line.contains("settled")));
        let case = report["cases"].as_array().unwrap().iter();
        let case = case.clone().find(|case| !case["line"].is_null()).unwrap();
        let state = case["state"].as_str().unwrap().to_string();
        (state, case["notes"].to_string())
    }

    /// The acceptance example of the issue.
    #[test]
    fn appears_once_however_often_the_analysis_runs() {
        let project = withdrawals();
        decide(&project, &[ACCEPTED, OPEN]);
        let report = edges(&project, 1);
        assert_eq!(report["cases"][0]["state"], "missing");
        assert_eq!(
            report["cases"][0]["notes"],
            json!(["no scenario has this name and requirement"])
        );

        add_cents(&project);
        let report = edges(&project, 1);
        assert_eq!(report["cases"][0]["state"], "missing");
        let note = "test:withdrawals/fr-001-cents is not linked to req:withdrawals/fr-001#1";
        assert_eq!(report["cases"][0]["notes"], json!([note]));

        add_cents_test(&project);
        let report = edges(&project, 1);
        assert_eq!(
            field(&report["cases"], "name"),
            [CENTS, TWICE, "Withdraw $10"]
        );
        assert_eq!(
            field(&report["cases"], "state"),
            ["covered", "unresolved", "covered"]
        );
        assert_eq!(report["needs_another_look"], 0);
        assert_eq!(edges(&project, 1), report);
    }

    #[test]
    fn is_listed_without_a_document() {
        let project = withdrawals();
        let report = edges(&project, 0);
        assert_eq!(report["file"], Value::Null);
        // the undecided line of the template names no requirement
        assert_eq!(report["summary"], json!({"covered": 1}));

        std::fs::remove_file(project.path().join(SCENARIOS)).unwrap();
        let result = project.run(&["edges", "--feature", "withdrawals"]);
        let text = result.assert_code(0).stdout();
        assert_eq!(text.matches("  no cases\n").count(), 2, "{result}");
    }

    #[test]
    fn needs_what_its_decision_needs() {
        for (line, state, note) in [
            (
                "a | FR-001 | dismissed | | | rare | settled by Ada",
                "dismissed",
                "[]",
            ),
            (
                "a | FR-001 | dismissed | | | rare | ",
                "unresolved",
                "who dismissed it",
            ),
            (
                "a | FR-001 | dismissed | | | | Ada",
                "unresolved",
                "without a reason",
            ),
            (
                "a | FR-001 | not applicable | | | settled | ",
                "not-applicable",
                "[]",
            ),
            (
                "a | FR-001 | not applicable | | | | ",
                "unresolved",
                "why it does not apply",
            ),
            (
                "a | FR-001 | accepted | rejected | | | ",
                "unresolved",
                "no source",
            ),
            (
                "a | FR-001 | accepted | | spec.md | | ",
                "unresolved",
                "no expected result",
            ),
            (
                "a | FR-001 | accepted | b | none.md | | ",
                "unresolved",
                "none.md does not exist",
            ),
            (
                "a | FR-001 | accepted | b | [spec](spec.md#x) | | ",
                "missing",
                "no scenario",
            ),
            (
                "a | FR-001 | accepted | b | specs/001-withdrawals/spec.md FR-001 | | ",
                "missing",
                "no scenario",
            ),
            ("a | FR-001 | maybe | | | | ", "unresolved", "is unknown"),
            ("a | FR-001 | | | | | ", "unresolved", "no decision"),
            (
                "a | FR-009 | open | | | | ",
                "unresolved",
                "FR-009 does not exist",
            ),
        ] {
            let (found, notes) = state_of(line);
            assert_eq!(found, state, "{line}: {notes}");
            assert!(notes.contains(note), "{line}: {notes}");
        }
    }

    #[test]
    fn that_is_written_down_twice_is_named() {
        let project = withdrawals();
        decide(&project, &[OPEN, OPEN]);
        let line =
            "| withdraw  $10 | boundary | yes | FR-001 | | test:withdrawals/fr-001 | | no |\n";
        project.write(SCENARIOS, project.read(SCENARIOS) + line);
        let report = edges(&project, 1);
        assert_eq!(field(&report["cases"], "name"), [TWICE, "Withdraw $10"]);
        let note = "line 6 of edges.md is about the same case";
        assert_eq!(report["cases"][0]["notes"], json!([note]));
        let note = "line 7 of scenarios.md is about the same case";
        assert_eq!(report["cases"][1]["notes"], json!([note]));
    }

    #[test]
    fn that_contradicts_its_scenario_is_named() {
        let project = withdrawals();
        decide(
            &project,
            &["Withdraw $10 | FR-001 | dismissed | | | rare | Ada"],
        );
        let case = &edges(&project, 1)["cases"][0];
        assert_eq!(case["state"], "dismissed");
        let note = "it is \"dismissed\", but the scenario applies";
        assert_eq!(case["notes"], json!([note]));

        let line = "Withdraw $10 | FR-001 | accepted | accepted | spec.md | | ";
        decide(&project, &[line]);
        edit(&project, SCENARIOS, "| yes | FR-001", "| no | FR-001");
        let case = &edges(&project, 1)["cases"][0];
        assert_eq!(case["state"], "unresolved");
        edit(&project, SCENARIOS, "| no | FR-001", "| ? | FR-001");
        let case = &edges(&project, 1)["cases"][0];
        assert_eq!(case["notes"], json!(["the scenario is undecided"]));
    }

    #[test]
    fn is_missing_if_its_test_is_for_an_older_revision() {
        let project = withdrawals();
        edit(
            &project,
            SPEC,
            "`req:withdrawals/fr-001#1`",
            "`req:withdrawals/fr-001#2`",
        );
        let case = &edges(&project, 1)["cases"][0];
        assert_eq!(case["state"], "missing");
        let note = "test:withdrawals/fr-001 was made for another revision";
        assert_eq!(case["notes"], json!([note]));
    }
}

// [test:edges/fr-005#1]
#[test]
fn a_failed_test_does_not_change_the_state() {
    let project = withdrawals();
    let args = ["edges", "--feature", "withdrawals"];
    let text = project.run(&args).assert_code(0).stdout().to_string();
    assert!(text.contains("  ✔ Withdraw $10: covered\n"), "{text}");
    assert!(text.contains("test:withdrawals/fr-001  passed\n"), "{text}");

    results(&project, "failed");
    let text = project.run(&args).assert_code(0).stdout().to_string();
    assert!(text.contains("  ✔ Withdraw $10: covered\n"), "{text}");
    assert!(text.contains("test:withdrawals/fr-001  failed\n"), "{text}");
    // the others keep their verdict, whatever edges.md says
    decide(&project, &[OPEN]);
    project.run(&args).assert_code(1);
    let scenarios = ["scenarios", "--feature", "withdrawals"];
    project.run(&scenarios).assert_code(1);
    project.run(&["trace"]).assert_code(0);
    project.run(&["verify"]).assert_code(1);
}

// [test:edges/fr-006#1]
#[test]
fn a_changed_requirement_asks_for_another_look() {
    let project = withdrawals();
    let dismissed = "Withdraw nothing | FR-001 | dismissed | | | rare | Ada";
    decide(&project, &[dismissed]);
    assert_eq!(edges(&project, 0)["needs_another_look"], 0);

    for (from, to) in [
        ("$10 or more", "$20 or more"),
        ("fr-001#1`", "fr-001#2`"),
        ("FR-001: Minimum", "FR-001: Limit"),
    ] {
        let before = project.read(SPEC);
        edit(&project, SPEC, from, to);
        let report = edges(&project, 1);
        let case = &report["cases"][0];
        assert_eq!(case["state"], "dismissed", "{to}");
        assert_eq!(case["needs_another_look"], true, "{to}");
        project.write(SPEC, before);
    }
    edges(&project, 0);

    let text = project.read(EDGES).replace(&fingerprint(&project), "");
    project.write(EDGES, text);
    let result = project.run(&["edges", "--feature", "withdrawals"]);
    let text = result.assert_code(1).stdout();
    assert!(
        text.contains("✘ Withdraw nothing: dismissed, needs another look\n"),
        "{result}"
    );
}

// [test:edges/fr-006-needs#1]
#[test]
fn needs_and_line_breaks_ask_for_no_other_look() {
    let project = withdrawals();
    decide(&project, &[ACCEPTED]);
    add_cents(&project);
    edit(&project, SPEC, "or more when", "or more\nwhen");
    assert_eq!(edges(&project, 1)["needs_another_look"], 0);
}

// [test:edges/fr-007#1]
#[test]
fn one_requirement_can_be_selected() {
    let project = withdrawals();
    decide(&project, &[OPEN]);
    project.write(
        "specs/002-other/spec.md",
        "# Feature Specification: Other\n",
    );
    let one = |id: &str, code: i32| {
        let args = ["edges", "--requirement", id, "--json"];
        project.run(&args).assert_code(code).json()
    };
    let report = one("withdrawals/fr-001", 1);
    assert_eq!(field(&report["cases"], "name"), [TWICE, "Withdraw $10"]);
    assert_eq!(
        field(&report["requirements"], "id"),
        ["req:withdrawals/fr-001#1"]
    );
    let report = one("req:withdrawals/fr-002#1", 0);
    assert_eq!(report["cases"], json!([]));

    let result = project.run(&["edges", "--requirement", "withdrawals/fr-009"]);
    let error = result.assert_code(2).stderr();
    assert!(error.contains("did you mean"), "{result}");
    let both = ["edges", "--requirement", "a/b", "--feature", "a"];
    project.run(&both).assert_code(2);
}

// [test:edges/fr-008#1]
#[test]
fn a_case_names_its_tasks() {
    let project = withdrawals();
    decide(&project, &[ACCEPTED, OPEN]);
    project.write(
        TASKS,
        "# Tasks\n\n## Phase 1: Limits\n\n\
         - [x] T001 Build it in src/withdraw.ts (`req:withdrawals/fr-001#1`)\n\
         - [ ] T002 Test \"withdraw\n  $10.001\" in src/withdraw.test.ts (`req:withdrawals/fr-001#1`)\n\
         - [x] T003 Reject \"Withdraw $10.001\" in src/withdraw.ts (`req:withdrawals/fr-001#1`)\n",
    );
    let report = edges(&project, 1);
    let tasks = json!([
        {"id": "T002", "done": false, "line": 6},
        {"id": "T003", "done": true, "line": 8},
    ]);
    assert_eq!(report["cases"][0]["tasks"], tasks);
    assert_eq!(report["cases"][1]["tasks"], json!([]));
}

/// The document and the skill come with `specknit init`.
#[test]
fn the_skill_and_the_template_are_installed() {
    let project = Sandbox::initialized();
    let skill = project.read(".claude/skills/specknit-edges/SKILL.md");
    assert!(skill.starts_with("---\nname: specknit-edges\n"), "{skill}");
    let template = project.read(".specify/templates/edges-template.md");
    assert!(template.contains(HEADER.lines().next().unwrap()));
}
