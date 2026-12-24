//! `specknit context`, and the choice of a feature without making it active.

mod common;

use common::Sandbox;
use common::example::{edit, example};
use serde_json::{Value, json};

const TASKS: &str = "specs/001-greeting/tasks.md";

/// The example with documents for the greeting, and `other` as active feature.
fn project() -> Sandbox {
    let project = example();
    project.write(
        "specs/002-other/spec.md",
        "# Feature Specification: Other\n",
    );
    project.write(
        ".specify/feature.json",
        "{\"feature_directory\":\"specs/002-other\"}\n",
    );
    project.write(
        TASKS,
        "# Tasks: Greeting\n\n\
         ## Phase 1: Setup\n\n\
         - [x] T001 Create the packages in pnpm-workspace.yaml\n\
         - [ ] T002 Choose a style\n\n\
         ## Phase 2: User Story 1 - By name (P1)\n\n\
         - [ ] T003 [P] [US1] Greet in apps/web/src/index.ts (`req:greeting/fr-001#1`)\n\
         - [ ] T004 [P] [US1] Escape in apps/web/src/index.ts per FR-001\n\n\
         ## Phase 3: User Story 2 - Without a name (P2)\n\n\
         - [ ] T005 [US2] Greet the world in packages/greeting/src/index.ts (`req:greeting/fr-002#1`)\n",
    );
    project.write(
        "specs/001-greeting/plan.md",
        "# Plan\n\nGeneral.\n\n## The page\n\nFR-001 is in `page`.\n\n\n## The default\n\nSee FR-002.\n\
         [NEEDS CLARIFICATION: which world?]\n",
    );
    project.write(
        "specs/001-greeting/contracts/page.yaml",
        "get:\n  summary: greeting/fr-001\n",
    );
    project
}

#[track_caller]
fn context(project: &Sandbox, dir: &str, args: &[&str]) -> Value {
    let result = project.run_in(dir, &[&["context", "--json"], args].concat());
    result.assert_code(0).json()
}

fn list<'a>(report: &'a Value, name: &str, field: &str) -> Vec<&'a Value> {
    let entries = report[name].as_array().unwrap().iter();
    entries.map(|entry| &entry[field]).collect()
}

// [test:context/fr-001#1]
#[test]
fn a_named_feature_is_used_without_becoming_active() {
    let project = project();
    let active = project.read(".specify/feature.json");
    for name in ["greeting", "001-greeting", "specs/001-greeting/"] {
        let args = ["feature", "status", "--feature", name, "--json"];
        let status = project.run(&args).assert_code(0).json();
        assert_eq!(status["feature"], "001-greeting", "{name}");
    }
    project.write(
        "specs/003-third/spec.md",
        "# Feature Specification: Third\n",
    );
    for (command, file) in [("plan", "plan.md"), ("tasks", "tasks.md")] {
        let args = [command, "setup", "--feature", "third", "--json"];
        let report = project.run(&args).assert_code(0).json();
        assert_eq!(report["created"], true);
        assert!(project.path().join("specs/003-third").join(file).is_file());
    }
    let status = project.run(&["feature", "status", "--json"]).json();
    assert_eq!(status["feature"], "002-other");
    assert_eq!(project.read(".specify/feature.json"), active);

    let result = project.run(&["feature", "status", "--feature", "nope"]);
    let message = result.assert_code(2).stderr();
    assert!(
        message.contains("known: 001-greeting, 002-escaping, 002-other"),
        "{result}"
    );
}

// [test:context/fr-002#1]
#[test]
fn sessions_get_their_own_work_in_every_directory() {
    let project = project();
    let web = ["--feature", "greeting", "--task", "T003"];
    let shared = ["--feature", "greeting", "--task", "T005"];
    let first = context(&project, "apps/web", &web);
    let second = context(&project, "packages/greeting", &shared);
    assert_eq!(list(&first, "tasks", "id"), ["T003"]);
    assert_eq!(list(&second, "tasks", "id"), ["T005"]);
    assert_eq!(
        list(&first, "requirements", "id"),
        ["req:greeting/fr-001#1"]
    );
    assert_eq!(
        list(&second, "requirements", "id"),
        ["req:greeting/fr-002#1"]
    );
    let links = first["requirements"][0]["links"].as_array().unwrap();
    assert_eq!(links[0]["file"], "apps/web/src/index.ts");
    assert_eq!(context(&project, "e2e", &web), first);

    // the active feature is the default, here one without tasks
    let other = context(&project, "", &[]);
    assert_eq!(other["feature"], "002-other");
    assert_eq!(other["tasks"], json!([]));
    let result = project.run(&["context", "--feature", "greeting", "--task", "T099"]);
    assert!(result.assert_code(2).stderr().contains("no task T099"));
}

// [test:context/fr-003#1]
#[test]
fn all_open_tasks_come_with_what_their_lines_say() {
    let report = context(&project(), "", &["--feature", "greeting"]);
    assert_eq!(
        list(&report, "tasks", "id"),
        ["T002", "T003", "T004", "T005"]
    );
    assert_eq!(
        report["tasks"][0]["unknown"],
        json!(["files", "requirements"])
    );
    let task = &report["tasks"][2];
    assert_eq!(task["files"], json!(["apps/web/src/index.ts"]));
    assert_eq!(task["phase"], "Phase 2: User Story 1 - By name (P1)");
    assert_eq!(
        (&task["parallel"], &task["story"]),
        (&json!(true), &json!("US1"))
    );
    let label = json!([{"id": "req:greeting/fr-001", "revision": null}]);
    assert_eq!(task["requirements"], label);
}

// [test:context/fr-004#1]
#[test]
fn only_the_relevant_parts_of_the_design_are_named() {
    let args = ["--feature", "greeting", "--task", "T003"];
    let report = context(&project(), "", &args);
    assert_eq!(
        report["sections"],
        json!([
            {
                "file": "specs/001-greeting/plan.md",
                "heading": "The page",
                "start_line": 5,
                "end_line": 7,
            },
            {
                "file": "specs/001-greeting/contracts/page.yaml",
                "heading": null,
                "start_line": 1,
                "end_line": 2,
            },
        ])
    );
}

// [test:context/fr-005#1]
mod warnings {
    use super::*;

    #[test]
    fn name_conflicts_between_tasks() {
        let project = project();
        let args = [
            "--feature",
            "greeting",
            "--task",
            "T003",
            "--task",
            "T004",
            "--task",
            "T005",
        ];
        let report = context(&project, "", &args);
        let unfinished = |task: &str| {
            json!({
                "kind": "unfinished-phase", "task": task,
                "phase": "Phase 1: Setup", "open": ["T002"],
            })
        };
        // the stories do not wait for each other
        assert_eq!(
            report["warnings"],
            json!([
                unfinished("T003"),
                unfinished("T004"),
                unfinished("T005"),
                {
                    "kind": "same-file",
                    "file": "apps/web/src/index.ts",
                    "tasks": ["T003", "T004"],
                },
            ])
        );
        edit(&project, TASKS, "- [ ] T002", "- [x] T002");
        let args = ["--feature", "greeting", "--task", "T003", "--task", "T005"];
        assert_eq!(context(&project, "", &args)["warnings"], json!([]));
    }

    #[test]
    fn name_outdated_and_unknown_requirements() {
        let project = project();
        edit(
            &project,
            TASKS,
            "- [ ] T002 Choose a style",
            "- [x] T002 Choose",
        );
        let spec = "specs/001-greeting/spec.md";
        edit(
            &project,
            spec,
            "`req:greeting/fr-001#1`",
            "`req:greeting/fr-001#2`",
        );
        edit(&project, TASKS, "greeting/fr-002#1", "greeting/fr-020#1");
        let report = context(&project, "", &["--feature", "greeting"]);
        assert_eq!(
            report["warnings"].as_array().unwrap()[1..],
            [
                json!({
                    "kind": "outdated-reference", "task": "T003",
                    "id": "req:greeting/fr-001#1", "current": "req:greeting/fr-001#2",
                }),
                json!({
                    "kind": "unknown-requirement", "task": "T005",
                    "id": "req:greeting/fr-020",
                }),
            ]
        );
        let links = report["requirements"][0]["links"].as_array().unwrap();
        assert!(links.iter().all(|link| link["outdated"] == true));
        let text = project.run(&["context", "--feature", "greeting"]);
        let warning =
            "T003 refers to req:greeting/fr-001#1, but the spec has req:greeting/fr-001#2";
        assert!(text.assert_code(0).stdout().contains(warning), "{text}");
    }
}

// [test:context/fr-006#1]
#[test]
fn open_questions_and_the_next_checks_are_named() {
    let project = project();
    let report = context(&project, "", &["--feature", "greeting"]);
    let question = &report["open_questions"][0];
    assert_eq!(question["file"], "specs/001-greeting/plan.md");
    assert_eq!(question["line"], 13);
    let checks = json!(["specknit lint", "specknit trace --feature greeting"]);
    assert_eq!(report["next_checks"], checks);
}

// [test:context/fr-008#1]
#[test]
fn links_to_other_requirements_are_shown() {
    let project = project();
    edit(
        &project,
        "specs/001-greeting/spec.md",
        "test:greeting/fr-001-page",
        "test:greeting/fr-001-page, req:greeting/fr-002#7",
    );
    let args = ["--feature", "greeting", "--task", "T003"];
    let report = context(&project, "", &args);
    let requirement = &report["requirements"][0];
    let dependency = &requirement["dependencies"][0];
    assert_eq!(dependency["reference"], "req:greeting/fr-002#7");
    assert_eq!(dependency["resolution"], "revision-mismatch");
    let links = requirement["links"].to_string();
    assert!(!links.contains("fr-002"), "{links}");
    let result = project.run(&[&["context"], &args[..]].concat());
    let text = "→ req:greeting/fr-001#1 needs req:greeting/fr-002#7";
    assert!(result.stdout().contains(text), "{result}");
    let args = ["context", "--feature", "greeting", "--task", "T005"];
    let result = project.run(&args);
    let text = "← req:greeting/fr-001#1 needs req:greeting/fr-002#7";
    assert!(result.stdout().contains(text), "{result}");
}
