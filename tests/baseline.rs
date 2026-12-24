//! `specknit baseline`: what became of each requirement.

mod common;

use common::example::edit;
use common::rewrite::{
    DECISIONS, EVIDENCE, INVENTORY, SCENARIOS, SPEC, decide, remove, requirement, target, workspace,
};
use common::{CliResult, Sandbox};

const FILE: &str = ".specify/baselines/original.json";

#[track_caller]
fn diff(project: &Sandbox, code: i32) -> CliResult {
    let result = project.run(&["baseline", "diff", "original", "--json"]);
    result.assert_code(code);
    result
}

/// The IDs with a classification, as they are now or were.
fn with(result: &CliResult, class: &str) -> Vec<String> {
    let report = result.json();
    let items = report["requirements"].as_array().unwrap().iter();
    let items = items.filter(|item| item["class"] == class);
    let id = items.map(|item| match item["after"].as_array().unwrap().first() {
        Some(after) => after["id"].as_str().unwrap().to_string(),
        None => item["before"]["id"].as_str().unwrap().to_string(),
    });
    id.collect()
}

fn frozen() -> Sandbox {
    let project = workspace();
    project
        .run(&["baseline", "create", "original"])
        .assert_code(0);
    project
}

// [test:baseline/fr-001#1]
#[test]
fn a_baseline_needs_nothing_but_its_file() {
    let project = frozen();
    let count = project.run(&["lint"]);
    count.assert_code(0); // no requirement is defined twice
    let file = project.read(FILE);
    let snapshot: serde_json::Value = serde_json::from_str(&file).unwrap();
    let documents = snapshot["documents"].as_object().unwrap();
    assert_eq!(
        documents.keys().collect::<Vec<_>>(),
        [
            "specs/001-registration/contracts/registration.md",
            "specs/001-registration/edges.md",
            SCENARIOS,
            SPEC,
            "specs/002-sign-in/spec.md",
        ]
    );
    let elsewhere = workspace();
    std::fs::remove_dir_all(elsewhere.path().join(".git")).unwrap();
    elsewhere.write(FILE, file);
    assert_eq!(with(&diff(&elsewhere, 0), "preserved").len(), 5);
}

// [test:baseline/fr-002#1]
#[test]
fn only_reviewed_requirements_are_frozen() {
    let project = workspace();
    edit(
        &project,
        EVIDENCE,
        "| approved | Confirmed by support",
        "| open | ",
    );
    let result = project.run(&["baseline", "create", "original"]);
    result.assert_code(2);
    assert!(
        result
            .stderr()
            .contains("req:registration/fr-001#1 is open"),
        "{result}"
    );
    assert!(!project.path().join(FILE).exists());

    let project = workspace();
    edit(&project, INVENTORY, "| excluded |", "| unexamined |");
    let result = project.run(&["baseline", "create", "original"]);
    result.assert_code(0);
    assert!(
        result.stdout().contains("1 entries of the inventory"),
        "{result}"
    );

    let project = workspace();
    std::fs::remove_dir_all(project.path().join(".specify/extraction")).unwrap();
    let result = project.run(&["baseline", "create", "original"]);
    result.assert_code(0);
    assert!(
        result
            .stdout()
            .contains("nothing shows that the requirements were reviewed"),
        "{result}"
    );
}

// [test:baseline/fr-003#1]
#[test]
fn a_baseline_never_changes() {
    let project = frozen();
    let before = project.read(FILE);
    edit(&project, SPEC, "disabled", "switched off");
    project
        .run(&["baseline", "create", "original"])
        .assert_code(2);
    assert_eq!(project.read(FILE), before);

    edit(
        &project,
        FILE,
        "at least 8 characters",
        "at least 9 characters",
    );
    let result = diff(&project, 2);
    assert!(
        result.stderr().contains("its content was changed"),
        "{result}"
    );
    for name in ["../x", "", "A b"] {
        project.run(&["baseline", "create", name]).assert_code(2);
    }
}

// [test:baseline/fr-004#1]
mod the_comparison {
    use super::*;

    #[test]
    fn has_a_word_for_each_requirement() {
        let project = target();
        remove(&project, 4);
        let result = diff(&project, 1);
        assert_eq!(
            with(&result, "preserved"),
            ["req:registration/fr-001#1", "req:sign-in/fr-001#1"]
        );
        assert_eq!(with(&result, "modified"), ["req:registration/fr-002#2"]);
        assert_eq!(with(&result, "added"), ["req:registration/fr-005#1"]);
        assert_eq!(with(&result, "removed"), ["req:registration/fr-003#1"]);
        assert_eq!(with(&result, "missing"), ["req:registration/fr-004#1"]);
        diff(&target(), 0);
    }

    #[test]
    fn ignores_the_technology() {
        let project = frozen();
        project.write(
            ".specify/memory/constitution.md",
            "# Constitution\n\nThe target runs on Elixir.\n",
        );
        project.run(&["adr", "new", "Use Phoenix"]).assert_code(0);
        assert_eq!(with(&diff(&project, 0), "preserved").len(), 5);
    }
}

// [test:baseline/fr-005#1]
mod a_decision {
    use super::*;

    #[test]
    fn needs_a_reason_and_a_name() {
        for line in [
            "| registration/fr-003 | | removed | | | Ada | |",
            "| registration/fr-003 | | removed | | Nobody needs it | | |",
            "| registration/fr-003 | | dropped | | Nobody needs it | Ada | |",
        ] {
            let project = frozen();
            remove(&project, 3);
            decide(&project, line);
            assert_eq!(
                with(&diff(&project, 1), "missing"),
                ["req:registration/fr-003#1"],
                "{line}"
            );
        }
    }

    #[test]
    fn has_to_fit() {
        let project = frozen();
        decide(
            &project,
            "| registration/fr-003 | | removed | | Nobody needs it | Ada | |",
        );
        let result = diff(&project, 1);
        assert!(
            result.stdout().contains("was removed, but is still in"),
            "{result}"
        );

        let project = frozen();
        decide(
            &project,
            "| registration/fr-044 | | removed | | Nobody needs it | Ada | |",
        );
        let result = diff(&project, 1);
        assert!(
            result
                .stdout()
                .contains("the baseline has no req:registration/fr-044"),
            "{result}"
        );
    }

    #[test]
    fn follows_a_renamed_requirement() {
        let project = frozen();
        edit(&project, SPEC, "FR-003: Fax number", "FR-007: Fax number");
        edit(
            &project,
            SPEC,
            "`req:registration/fr-003#1`",
            "`req:registration/fr-007#1`",
        );
        assert_eq!(
            with(&diff(&project, 1), "missing"),
            ["req:registration/fr-003#1"]
        );
        decide(
            &project,
            "| registration/fr-003 | | renamed | registration/fr-007 | | | |",
        );
        // the title has the number
        let result = diff(&project, 0);
        assert_eq!(with(&result, "preserved").len(), 5, "{result}");
        assert!(with(&result, "added").is_empty());

        edit(
            &project,
            DECISIONS,
            "registration/fr-007 |",
            "registration/fr-008 |",
        );
        assert_eq!(with(&diff(&project, 1), "missing").len(), 1);
    }

    #[test]
    fn follows_the_parts_of_a_requirement() {
        let project = frozen();
        remove(&project, 4);
        let text = project.read(SPEC)
            + &requirement(
                8,
                "Required e-mail",
                "The form MUST name an empty e-mail address.",
            )
            + &requirement(
                9,
                "Required password",
                "The form MUST name an empty password.",
            );
        project.write(SPEC, text);
        decide(
            &project,
            "| registration/fr-004 | | split | registration/fr-008, registration/fr-009 | | | |",
        );
        let result = diff(&project, 0);
        assert_eq!(with(&result, "modified").len(), 1, "{result}");
        assert!(with(&result, "added").is_empty(), "{result}");
    }
}

// [test:baseline/fr-006#1]
#[test]
fn a_lost_scenario_is_a_loss() {
    let project = target();
    let text = project.read(SCENARIOS);
    let lines = text
        .lines()
        .filter(|line| !line.contains("The input is kept"));
    project.write(SCENARIOS, lines.collect::<Vec<_>>().join("\n") + "\n");
    let result = diff(&project, 1);
    let lost = &result.json()["lost_scenarios"];
    assert_eq!(
        lost[0]["name"], "The input is kept after an error",
        "{result}"
    );

    decide(
        &project,
        "| registration/fr-004 | The input is kept after an error | removed | | Too hard | Ada | |",
    );
    diff(&project, 0);
}

// [test:baseline/fr-007#1]
#[test]
fn a_new_text_at_the_same_revision_is_marked() {
    let project = frozen();
    edit(
        &project,
        SPEC,
        "at least 8 characters",
        "at least 12 characters",
    );
    let result = diff(&project, 0);
    assert_eq!(with(&result, "modified"), ["req:registration/fr-002#1"]);
    let text = project.run(&["baseline", "diff", "original"]);
    assert!(
        text.stdout().contains("changed at the same revision"),
        "{text}"
    );
}
