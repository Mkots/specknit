//! The modes of `specknit init`.

mod common;

use std::collections::BTreeSet;
use std::fs;

use common::example::edit;
use common::report::Report;
use common::{Sandbox, tag};

const CONFIG: &str = "specknit.toml";
const PLAN: &str = ".claude/skills/specknit-plan/SKILL.md";
const EDGES: &str = ".claude/skills/specknit-edges/SKILL.md";
const PAID: &str = "The card is charged";
const MODES: [&str; 4] = ["--minimal", "--standard", "--strict", "--existing"];

fn initialized(mode: &str) -> Sandbox {
    let project = Sandbox::new();
    project.run(&["init", mode]).assert_code(0);
    project
}

/// The skills that are there, without their common prefix.
fn skills(project: &Sandbox) -> BTreeSet<String> {
    let skills = fs::read_dir(project.path().join(".claude/skills")).unwrap();
    let names = skills.map(|entry| entry.unwrap().file_name().into_string().unwrap());
    names
        .filter_map(|name| Some(name.strip_prefix("specknit-")?.to_string()))
        .collect()
}

fn read(project: &Sandbox, path: &str) -> String {
    fs::read_to_string(project.path().join(path)).unwrap()
}

/// A requirement with its code and a passed test.
fn implement(project: &Sandbox) {
    project.write(
        "specs/001-shop/spec.md",
        "# Shop\n\n#### FR-001: Pay\n\n`req:shop/fr-001#1`\n\nThe shop MUST charge the card.\n\nNeeds: impl, test\n",
    );
    let code = tag("impl:shop/fr-001#1") + "export const pay = 1;\n";
    project.write("web/shop.ts", code);
    project.write(
        "web/shop.test.ts",
        "import { expect, test } from \"vitest\";\n".to_string()
            + &tag("test:shop/fr-001#1")
            + "test(\"pays\", () => {\n  expect(1).toBe(1);\n});\n",
    );
    Report::new("vitest", "web", "web")
        .test(project, "shop.test.ts", "pays", "passed")
        .write(project);
}

/// Accept the scenario as an edge case, with the current text of the requirement.
fn decide_the_case(project: &Sandbox) {
    let write = |fingerprint: &str| {
        let case =
            format!("| {PAID} | FR-001 | accepted | It is paid | spec.md | | | {fingerprint} |");
        project.write(
            "specs/001-shop/edges.md",
            "# Edge cases\n\n\
             | Case | Requirement | Decision | Expected | Source | Reason | Decided by | Checked against |\n\
             |---|---|---|---|---|---|---|---|\n"
                .to_string()
                + &case
                + "\n",
        );
    };
    write("");
    let result = project.run(&["edges", "--feature", "shop", "--json"]);
    let report = result.json();
    write(report["requirements"][0]["fingerprint"].as_str().unwrap());
}

// [test:init-modes/fr-001#1]
mod choosing_a_mode {
    use super::*;

    #[test]
    fn only_one_mode_can_be_chosen() {
        let project = Sandbox::new();
        let result = project.run(&["init", "--minimal", "--strict"]);
        result.assert_code(2);
        assert!(!project.path().join(".specify").exists());
    }

    #[test]
    fn without_a_mode_everything_is_installed_and_no_settings_are_written() {
        let project = Sandbox::initialized();
        assert_eq!(skills(&project), skills(&initialized("--strict")));
        assert!(!project.path().join(CONFIG).exists());
        assert!(!read(&project, ".specify/specknit.json").contains("\"mode\""));
    }
}

// [test:init-modes/fr-002#1]
#[test]
fn each_mode_has_the_skills_of_the_smaller_ones() {
    let [minimal, standard, strict, existing] = MODES.map(|mode| skills(&initialized(mode)));
    assert!(minimal.is_subset(&standard) && standard.is_subset(&strict));
    assert!(minimal.len() < standard.len() && standard.len() < strict.len());
    assert_eq!(standard, existing);
    for skill in ["edges", "review-tests"] {
        assert!(
            !standard.contains(skill) && strict.contains(skill),
            "{skill}"
        );
    }
    for skill in ["specify", "plan", "tasks", "implement"] {
        assert!(minimal.contains(skill), "{skill}");
    }
}

// [test:init-modes/fr-003#1]
#[test]
fn an_update_keeps_the_mode() {
    for mode in MODES {
        let project = initialized(mode);
        let before = skills(&project);
        let result = project.run(&["init"]);
        let report = result.assert_code(0).stdout();
        assert!(report.contains(": 0 files written"), "{mode}: {result}");
        assert_eq!(skills(&project), before, "{mode}");
    }
}

// [test:init-modes/fr-004#1]
mod the_settings {
    use super::*;

    #[test]
    fn a_mode_chooses_the_policy() {
        for (mode, policy) in MODES.iter().zip(["basic", "standard", "strict", "basic"]) {
            let project = initialized(mode);
            let check = project.run(&["check"]);
            let expected = format!("{policy}, from policy");
            assert!(check.stdout().contains(&expected), "{mode}: {check}");
        }
    }

    #[test]
    fn settings_that_cannot_be_read_stop_init_before_it_writes() {
        let project = Sandbox::new();
        project.write(CONFIG, "policy = \n");
        project.run(&["init", "--standard"]).assert_code(2);
        assert!(!project.path().join(".specify").exists());
        assert_eq!(read(&project, CONFIG), "policy = \n");
    }
}

// [test:init-modes/fr-005#1]
mod a_change_of_the_mode {
    use super::*;

    #[test]
    fn a_change_between_any_two_modes_keeps_the_text_of_the_user() {
        let settings = "# ours\n[lint]\nfail_on = \"warning\" # strict here\n";
        for from in MODES {
            for to in MODES {
                for force in [false, true] {
                    let project = Sandbox::new();
                    project.write(CONFIG, settings);
                    project.run(&["init", from]).assert_code(0);
                    project.write(PLAN, "our plan\n");
                    project.write(".specify/memory/constitution.md", "our rules\n");
                    project.write(".claude/skills/own/SKILL.md", "our skill\n");
                    let before = skills(&project);
                    let args = [&["init", to][..], if force { &["--force"] } else { &[] }].concat();
                    let result = project.run(&args);
                    result.assert_code(0);

                    let name = format!("{from} {to} {force}");
                    assert!(skills(&project).is_superset(&before), "{name}");
                    assert_eq!(read(&project, PLAN) == "our plan\n", !force, "{name}");
                    assert!(read(&project, CONFIG).ends_with(settings), "{name}");
                    let constitution = read(&project, ".specify/memory/constitution.md");
                    assert_eq!(constitution, "our rules\n", "{name}");
                    assert_eq!(read(&project, ".claude/skills/own/SKILL.md"), "our skill\n");
                }
            }
        }
    }

    #[test]
    fn a_policy_of_the_user_survives_even_force() {
        for own in ["policy = \"basic\"\n", "[policy]\nrequire_edges = true\n"] {
            let project = Sandbox::new();
            project.write(CONFIG, own);
            let result = project.run(&["init", "--strict", "--force"]);
            let report = result.assert_code(0).stdout();
            assert!(report.contains("has a policy of its own"), "{result}");
            assert_eq!(read(&project, CONFIG), own);
        }
    }

    #[test]
    fn a_smaller_mode_names_the_other_skills_and_updates_those_that_stay() {
        let project = initialized("--strict");
        let result = project.run(&["init", "--minimal"]);
        let report = result.assert_code(0).stdout();
        assert!(report.contains(EDGES), "{result}");
        assert!(read(&project, CONFIG).contains("policy = \"basic\""));

        let current = read(&project, EDGES);
        common::outdated_file(&project, EDGES, "older\n");
        project.run(&["init"]).assert_code(0);
        assert_eq!(read(&project, EDGES), current);

        // Once deleted, it does not come back.
        fs::remove_file(project.path().join(EDGES)).unwrap();
        project.run(&["init"]).assert_code(0);
        assert!(!project.path().join(EDGES).exists());
        project.run(&["check"]).assert_code(0);
    }
}

// [test:init-modes/fr-006#1]
#[test]
fn the_next_steps_name_nothing_that_the_mode_leaves_out() {
    for mode in MODES {
        let project = Sandbox::new();
        let result = project.run(&["init", mode]);
        let report = result.assert_code(0).stdout();
        let next = report.lines().find(|line| line.starts_with("Next: "));
        let next = next.unwrap_or_else(|| panic!("{result}"));
        let installed = skills(&project);
        let mut named = next.split("/specknit-").skip(1).map(|rest| {
            let end = rest.find(|c: char| !c.is_ascii_lowercase() && c != '-');
            &rest[..end.unwrap_or(rest.len())]
        });
        assert!(named.all(|skill| installed.contains(skill)), "{next}");
    }
    let minimal = Sandbox::new()
        .run(&["init", "--minimal"])
        .stdout()
        .to_string();
    for term in [
        "constitution",
        "gate",
        "scenario",
        "edge",
        "review",
        "policy",
    ] {
        let next = minimal.lines().last().unwrap();
        assert!(!next.contains(term), "{next}");
    }
}

// [test:init-modes/fr-007#1]
#[test]
fn a_preview_shows_what_a_mode_does_and_writes_nothing() {
    let project = initialized("--minimal");
    let manifest = read(&project, ".specify/specknit.json");
    let result = project.run(&["init", "--strict", "--diff"]);
    let output = result.assert_code(0).stdout();
    for expected in [EDGES, "-policy = \"basic\"", "+policy = \"strict\""] {
        assert!(output.contains(expected), "{expected} in {result}");
    }
    assert!(!project.path().join(EDGES).exists());
    assert!(read(&project, CONFIG).contains("policy = \"basic\""));
    assert_eq!(read(&project, ".specify/specknit.json"), manifest);
}

// [test:init-modes/fr-008#1]
mod the_first_result {
    use super::*;

    #[test]
    fn a_minimal_or_existing_project_passes_without_scenarios_edges_and_reviews() {
        for mode in ["--minimal", "--existing"] {
            let project = initialized(mode);
            project.run(&["trace"]).assert_code(0);
            if mode == "--existing" {
                project.run(&["adoption", "record"]).assert_code(0);
            }
            implement(&project);
            project.run(&["trace"]).assert_code(0);
            project.run(&["gate"]).assert_code(0);
            edit(&project, "web/shop.ts", "fr-001#1", "fr-001#2");
            project.run(&["trace"]).assert_code(1);
        }
    }

    #[test]
    fn the_other_modes_say_what_is_missing_until_the_gate_passes() {
        for (mode, missing) in [
            ("--standard", &["policy.scenarios"][..]),
            (
                "--strict",
                &["policy.scenarios", "policy.edges", "policy.review"],
            ),
        ] {
            let project = initialized(mode);
            implement(&project);
            project.run(&["trace"]).assert_code(0);
            let result = project.run(&["gate"]);
            for code in missing {
                assert!(result.assert_code(1).stdout().contains(code), "{result}");
            }

            project.write(
                "specs/001-shop/scenarios.md",
                "# Scenarios\n\n\
             | Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |\n\
             |---|---|---|---|---|---|---|---|\n\
             | The card is charged | success | yes | FR-001 | | test:shop/fr-001 | | no |\n",
            );
            if mode == "--strict" {
                decide_the_case(&project);
                let result = project.run(&["gate"]);
                let report = result.assert_code(1).stdout();
                assert_eq!(report.matches('✘').count(), 1, "{result}");
                common::review::approve(&project, "shop", PAID);
            }
            project.run(&["gate"]).assert_code(0);
        }
    }
}
