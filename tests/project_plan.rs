//! `specknit tasks ready --all` and `waves --all`, and tasks that depend on
//! tasks of other features.

mod common;

use common::Sandbox;
use serde_json::{Value, json};

/// A project with these features and task lists. `None` is a feature without a
/// `tasks.md`.
fn project(features: &[(&str, Option<&str>)]) -> Sandbox {
    let project = Sandbox::new();
    project.write(".specify/feature.json", "{}\n");
    for (feature, tasks) in features {
        let group = feature.trim_start_matches(|c: char| c.is_ascii_digit() || c == '-');
        let spec = format!("# {group}\n\n`req:{group}/fr-001#1`\n\nIt MUST work.\n");
        project.write(format!("specs/{feature}/spec.md"), spec);
        if let Some(tasks) = tasks {
            set(&project, feature, tasks);
        }
    }
    project
}

fn set(project: &Sandbox, feature: &str, tasks: &str) {
    let text = format!("# Tasks\n\n## Phase 1: All\n\n{tasks}");
    project.write(format!("specs/{feature}/tasks.md"), text);
}

#[track_caller]
fn all(project: &Sandbox, command: &str, code: i32) -> Value {
    let result = project.run(&["tasks", command, "--all", "--json"]);
    result.assert_code(code).json()
}

#[track_caller]
fn one(project: &Sandbox, command: &str, feature: &str, code: i32) -> Value {
    let args = ["tasks", command, "--feature", feature, "--json"];
    project.run(&args).assert_code(code).json()
}

fn ids(tasks: &Value) -> Vec<&str> {
    let tasks = tasks.as_array().unwrap().iter();
    tasks.map(|task| task["id"].as_str().unwrap()).collect()
}

fn messages(findings: &Value) -> Vec<&str> {
    let findings = findings.as_array().unwrap().iter();
    let messages = findings.map(|finding| finding["message"].as_str().unwrap());
    messages.collect()
}

#[track_caller]
fn assert_shown(text: &str, expected: &str) {
    assert!(text.contains(expected), "{expected}\nis not in\n{text}");
}

const LOGIN: &str = "- [ ] T001 Write src/login.rs\n- [ ] T002 [P] Test tests/login.rs\n";
const SHOP: &str = "\
- [ ] T001 [P] Sell in src/shop.rs (depends on login/T001)
- [ ] T002 [P] Pay in src/pay.rs
- [ ] T003 [P] Refund in src/refund.rs (depends on Login/t001, T002)
";

fn shop() -> Sandbox {
    project(&[("001-login", Some(LOGIN)), ("002-shop", Some(SHOP))])
}

// [test:project-plan/fr-001#1]
#[test]
fn a_prerequisite_can_name_a_task_of_another_feature() {
    let project = shop();
    let args = ["context", "--feature", "shop", "--json"];
    let context = project.run(&args).assert_code(0).json();
    let named = |index: usize| &context["tasks"][index]["prerequisites"];
    assert_eq!(*named(0), json!(["login/T001"]));
    assert_eq!(*named(2), json!(["login/T001", "T002"]));

    // the group of the feature itself says nothing new
    set(
        &project,
        "002-shop",
        "- [ ] T001 [P] src/a.rs\n- [ ] T002 [P] src/b.rs (depends on shop/T001)\n",
    );
    let ready = one(&project, "ready", "shop", 0);
    assert_eq!(ready["blocked"][0]["needs"][0]["id"], "T001");

    // the name of the directory is no ID group
    set(
        &project,
        "002-shop",
        "- [ ] T001 Sell in src/shop.rs (depends on 001-login/T001)\n",
    );
    let ready = one(&project, "ready", "shop", 1);
    assert_eq!(ready["problems"][0]["kind"], "unreadable-prerequisite");
}

// [test:project-plan/fr-002#1]
mod a_task_that_needs_another_feature {
    use super::*;

    #[test]
    fn waits_until_that_task_is_done() {
        let project = shop();
        let ready = one(&project, "ready", "shop", 0);
        assert_eq!(ids(&ready["ready"]), ["T002"]);
        assert_eq!(ids(&ready["blocked"]), ["T001", "T003"]);
        let need = json!({
            "id": "login/T001",
            "line": 5,
            "tasks_file": "specs/001-login/tasks.md",
            "because": "prerequisite",
        });
        assert_eq!(ready["blocked"][0]["needs"], json!([need]));
        let ready = all(&project, "ready", 0);
        assert_eq!(ids(&ready["ready"]), ["login/T001", "shop/T002"]);
        assert_eq!(
            ids(&ready["blocked"]),
            ["login/T002", "shop/T001", "shop/T003"]
        );

        set(&project, "001-login", &LOGIN.replacen("[ ]", "[x]", 1));
        let ready = one(&project, "ready", "shop", 0);
        assert_eq!(ids(&ready["ready"]), ["T001", "T002"]);
        let ready = all(&project, "ready", 0);
        assert_eq!(
            ids(&ready["ready"]),
            ["login/T002", "shop/T001", "shop/T002"]
        );
        assert_eq!(ids(&ready["completed"]), ["login/T001"]);
    }

    #[test]
    fn waits_for_nothing_else_of_it() {
        // neither the phase nor the missing [P] of one feature holds up another
        let project = project(&[
            (
                "001-login",
                Some("- [ ] T001 src/a.rs\n- [ ] T002 src/b.rs\n"),
            ),
            (
                "002-shop",
                Some("- [ ] T001 src/c.rs\n## Phase 2: More\n- [ ] T002 src/d.rs\n"),
            ),
        ]);
        let ready = all(&project, "ready", 0);
        assert_eq!(ids(&ready["ready"]), ["login/T001", "shop/T001"]);
        assert_eq!(ready["waiting"], json!([]));
        assert_eq!(
            ready["blocked"][1]["needs"],
            json!([{
                "id": "shop/T001",
                "line": 5,
                "tasks_file": "specs/002-shop/tasks.md",
                "because": "phase",
            }])
        );
    }

    #[test]
    fn is_shown_in_the_plan_of_its_feature() {
        let project = shop();
        let waves = one(&project, "waves", "shop", 0);
        assert_eq!(ids(&waves["waves"][0]["tasks"]), ["T002"]);
        assert_eq!(waves["waves"].as_array().unwrap().len(), 1);
        assert_eq!(ids(&waves["blocked"]), ["T001", "T003"]);
        let text = project.run(&["tasks", "waves", "--feature", "shop"]);
        assert_shown(
            text.assert_code(0).stdout(),
            "In no wave, because of a task that is not scheduled here\n  \
             T001  needs login/T001 (prerequisite)\n",
        );

        let graph = one(&project, "graph", "shop", 0);
        assert_eq!(ids(&graph["tasks"]), ["T001", "T002", "T003"]);
        assert_eq!(graph["tasks"][0]["state"], "blocked");
        assert_eq!(ids(&graph["tasks"][0]["needs"]), ["login/T001"]);
        let args = ["tasks", "graph", "--feature", "shop", "--mermaid"];
        let diagram = project.run(&args);
        let diagram = diagram.assert_code(0).stdout();
        assert_shown(diagram, "    n3[\"login/T001\"]:::other\n");
        assert_shown(diagram, "    n3 --> n0\n");
    }
}

// [test:project-plan/fr-003#1]
mod broken_plans {
    use super::*;

    #[test]
    fn name_a_prerequisite_that_leads_nowhere() {
        let tasks = "- [ ] T001 src/a.rs (depends on login/T009, nothing/T001, empty/T001)\n";
        let project = project(&[
            ("001-login", Some(LOGIN)),
            ("002-shop", Some(tasks)),
            ("003-empty", None),
        ]);
        let expected = |id: &str| {
            [
                format!("{id} depends on login/T009, which does not exist"),
                format!(
                    "{id} depends on nothing/T001, but there is no feature with the ID group nothing"
                ),
                format!("{id} depends on empty/T001, but the feature empty has no tasks.md"),
            ]
        };
        let report = one(&project, "ready", "shop", 1);
        assert_eq!(messages(&report["problems"]), expected("T001"));
        assert_eq!(report.get("ready"), None);
        let report = all(&project, "ready", 1);
        assert_eq!(messages(&report["problems"]), expected("shop/T001"));
        assert_eq!(
            report["problems"][0]["tasks_file"],
            "specs/002-shop/tasks.md"
        );
    }

    #[test]
    fn name_a_cycle_with_its_path_in_each_feature_on_it() {
        let project = project(&[
            (
                "001-login",
                Some("- [ ] T001 [P] src/a.rs (depends on shop/T002)\n"),
            ),
            (
                "002-shop",
                Some("- [ ] T001 [P] src/b.rs\n- [ ] T002 [P] src/c.rs (depends on pay/T001)\n"),
            ),
            (
                "003-pay",
                Some("- [ ] T001 [P] src/d.rs (depends on login/T001)\n"),
            ),
            ("004-other", Some("- [ ] T001 [P] src/e.rs\n")),
        ]);
        let cycle =
            |path: &str| format!("a cycle, in which each task depends on the next one: {path}");
        let report = all(&project, "ready", 1);
        let expected = cycle("login/T001 → shop/T002 → pay/T001 → login/T001");
        assert_eq!(messages(&report["problems"]), [expected]);
        // the feature that is not on it goes on
        assert_eq!(ids(&report["ready"]), ["other/T001"]);
        let ok = report["features"].as_array().unwrap().iter();
        let ok: Vec<_> = ok.map(|feature| &feature["ok"]).collect();
        assert_eq!(ok, [false, false, false, true]);

        let report = one(&project, "waves", "shop", 1);
        let expected = cycle("T002 → pay/T001 → login/T001 → T002");
        assert_eq!(messages(&report["problems"]), [expected]);
        assert_eq!(report["problems"][0]["line"], 6);
        one(&project, "ready", "other", 0);
    }

    #[test]
    fn are_all_features_on_cycles_that_share_a_task() {
        let back = "- [ ] T001 [P] src/b.rs (depends on login/T001)\n- [ ] T002 [P] src/c.rs\n";
        let login = "- [ ] T001 src/a.rs (depends on shop/T001, pay/T001)\n";
        let project = project(&[
            ("001-login", Some(login)),
            ("002-shop", Some(back)),
            ("003-pay", Some(back)),
        ]);
        let report = all(&project, "ready", 1);
        let expected = [
            "a cycle, in which each task depends on the next one: login/T001 → shop/T001 → \
             login/T001",
            "a cycle, in which each task waits for the next one: pay/T001 → login/T001 → pay/T001",
        ];
        assert_eq!(messages(&report["problems"]), expected);
        assert_eq!(report["ready"], json!([]));
    }

    #[test]
    fn name_a_cycle_through_the_order_of_a_document() {
        let project = project(&[
            (
                "001-login",
                Some("- [ ] T001 src/a.rs (depends on shop/T002)\n- [ ] T002 src/b.rs\n"),
            ),
            (
                "002-shop",
                Some("- [ ] T001 src/c.rs (depends on login/T002)\n- [ ] T002 src/d.rs\n"),
            ),
        ]);
        let report = all(&project, "waves", 1);
        let expected = "login/T001 depends on shop/T002, but shop/T002 comes after shop/T001, and \
                        not both have [P], and shop/T001 depends on login/T002, and login/T002 \
                        comes after login/T001, and not both have [P]";
        assert_eq!(messages(&report["problems"]), [expected]);
        assert_eq!(report["waves"], json!([]));
        for feature in ["login", "shop"] {
            let report = one(&project, "ready", feature, 1);
            assert_eq!(report["problems"][0]["kind"], "contradiction", "{report}");
        }
    }

    #[test]
    fn name_a_task_that_two_features_with_one_group_have() {
        let project = project(&[
            ("001-login", Some("- [ ] T001 src/a.rs\n")),
            ("002-login", Some("- [ ] T001 src/b.rs\n")),
        ]);
        let report = all(&project, "ready", 1);
        let expected = "login/T001 is used more than once, in specs/001-login/tasks.md:5 and \
                        specs/002-login/tasks.md:5";
        assert_eq!(messages(&report["problems"]), [expected]);
        assert_eq!(report["ready"], json!([]));
    }
}

// [test:project-plan/fr-004#1]
mod all_features {
    use super::*;

    #[test]
    fn are_planned_without_those_that_cannot_be() {
        let project = project(&[
            ("001-login", Some("- [ ] T001 src/a.rs (depends on T007)\n")),
            ("002-shop", Some(SHOP)),
            ("003-later", None),
        ]);
        let report = all(&project, "ready", 1);
        assert_eq!(report["ok"], false);
        assert_eq!(ids(&report["ready"]), ["shop/T002"]);
        assert_eq!(ids(&report["blocked"]), ["shop/T001", "shop/T003"]);
        let features = &report["features"];
        assert_eq!(
            features[0],
            json!({
                "feature": "001-login",
                "group": "login",
                "feature_directory": "specs/001-login",
                "tasks_file": "specs/001-login/tasks.md",
                "planned": true,
                "ok": false,
                "open": 1,
            })
        );
        assert_eq!(features[1]["ok"], true);
        assert_eq!(features[2]["planned"], false);
        // whoever waits for a task that nobody is told to do learns about it
        let expected = "shop/T001 waits for login/T001, but specs/001-login/tasks.md has problems, \
                        so that nobody is told to do it";
        assert_eq!(messages(&report["review"])[0], expected);

        let text = project.run(&["tasks", "ready", "--all"]);
        let expected = "\
All features (2 of 3 have a tasks.md)

Problems. The features that they are about are not scheduled until they are solved
  ✘ specs/001-login/tasks.md:5  login/T001 depends on login/T007, which does not exist

Not in this plan
  specs/001-login  has problems, open tasks: 1
  specs/003-later  has no tasks.md

Ready, can start together
  shop/T002  [P] Pay in src/pay.rs
        specs/002-shop/tasks.md:6  src/pay.rs

Blocked
  shop/T001  needs login/T001 (prerequisite)
  shop/T003  needs login/T001 (prerequisite), shop/T002 (prerequisite)

To review
  ⚠ specs/002-shop/tasks.md:5  shop/T001 waits for login/T001, but specs/001-login/tasks.md has problems, so that nobody is told to do it
  ⚠ specs/002-shop/tasks.md:7  shop/T003 waits for login/T001, but specs/001-login/tasks.md has problems, so that nobody is told to do it
";
        assert_eq!(text.assert_code(1).stdout(), expected);
    }

    #[test]
    fn may_have_directories_without_an_id_group() {
        let project = project(&[("001-login", Some(LOGIN))]);
        project.write("specs/заметки/notes.md", "No feature\n");
        all(&project, "ready", 0);
        set(&project, "заметки", LOGIN);
        let report = all(&project, "ready", 1);
        assert_eq!(report["problems"][0]["kind"], "no-group");
        assert_eq!(report["features"][1]["group"], Value::Null);
        assert_eq!(ids(&report["ready"]), ["login/T001"]);
    }

    #[test]
    fn need_at_least_one_task_list() {
        let project = project(&[("001-login", None)]);
        let result = project.run(&["tasks", "ready", "--all"]);
        assert_shown(result.assert_code(2).stderr(), "no feature has a tasks.md");
        let result = project.run(&["tasks", "ready", "--all", "--feature", "login"]);
        assert_shown(result.assert_code(2).stderr(), "cannot be used with");
    }

    #[test]
    fn show_no_old_references_of_completed_tasks() {
        let tasks = "- [x] T001 src/a.rs (`req:login/fr-009#1`)\n\
                     - [ ] T002 src/b.rs (`req:login/fr-008#1`)\n";
        let project = project(&[("001-login", Some(tasks))]);
        let report = all(&project, "ready", 0);
        let expected = "login/T002 refers to req:login/fr-008, which is not defined";
        assert_eq!(messages(&report["review"]), [expected]);
        let report = one(&project, "ready", "login", 0);
        assert_eq!(report["review"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn are_completed_when_nothing_is_open() {
        let project = project(&[("001-login", Some("- [x] T001 src/a.rs\n"))]);
        for command in ["ready", "waves"] {
            let result = project.run(&["tasks", command, "--all"]);
            let text = result.assert_code(0).stdout();
            assert_shown(text, "nothing, all tasks are completed");
        }
    }
}

// [test:project-plan/fr-005#1]
mod conflicts {
    use super::*;

    #[track_caller]
    fn waiting(first: &str, second: &str) -> String {
        let project = project(&[("001-login", Some(first)), ("002-shop", Some(second))]);
        let report = all(&project, "ready", 0);
        assert_eq!(ids(&report["ready"]), ["login/T001"]);
        assert_eq!(ids(&report["waiting"]), ["shop/T001"]);
        let text = project.run(&["tasks", "ready", "--all"]);
        let line = text
            .stdout()
            .lines()
            .find(|line| line.starts_with("  shop/T001"));
        line.unwrap().trim().to_string()
    }

    #[test]
    fn are_files_and_directories_in_common() {
        for (first, second, path) in [
            ("src/a.rs", "src/a.rs", "src/a.rs"),
            ("src/", "src/a.rs", "src/a.rs"),
            ("src/a/b.rs", "src/a/", "src/a/b.rs"),
            // not there yet
            (
                "config.json and src/a.rs",
                "config.json and src/b.rs",
                "config.json",
            ),
        ] {
            let [first, second] = [first, second].map(|files| format!("- [ ] T001 Edit {files}\n"));
            let expected = format!("shop/T001  shares {path} with login/T001");
            assert_eq!(waiting(&first, &second), expected);
        }
    }

    #[test]
    fn are_tasks_that_do_not_say_what_they_do() {
        let known = "- [ ] T001 [P] Edit src/a.rs\n";
        let no_file = "- [ ] T001 [P] Try it\n";
        let in_words = "- [ ] T001 [P] Edit src/b.rs (depends on the schema)\n";
        for (first, second, reason) in [
            (known, no_file, "because shop/T001 names no file"),
            (no_file, known, "because login/T001 names no file"),
            (
                known,
                in_words,
                "because shop/T001 has a prerequisite in words",
            ),
        ] {
            let expected = format!("shop/T001  goes after login/T001, {reason}");
            assert_eq!(waiting(first, second), expected);
        }
    }
}

// [test:project-plan/fr-006#1]
#[test]
fn the_waves_go_through_all_features() {
    let project = project(&[
        ("001-login", Some(LOGIN)),
        (
            "002-shop",
            Some("- [ ] T001 src/shop.rs (depends on login/T002)\n- [ ] T002 src/login.rs\n"),
        ),
        ("003-pay", Some("- [ ] T001 src/login.rs\n")),
    ]);
    let report = all(&project, "waves", 0);
    let waves = report["waves"].as_array().unwrap().iter();
    let waves: Vec<_> = waves.map(|wave| ids(&wave["tasks"]).join(" ")).collect();
    let expected = [
        "login/T001",
        "login/T002 pay/T001",
        "shop/T001",
        "shop/T002",
    ];
    assert_eq!(waves, expected);
    let held = &report["waves"][0]["waiting"][0];
    assert_eq!(held["id"], "pay/T001");
    assert_eq!(held["conflicts"][0]["path"], "src/login.rs");

    // without a feature, what depends on it is in no wave
    set(&project, "001-login", &format!("{LOGIN}- [ ] T002 Again\n"));
    let report = all(&project, "waves", 1);
    assert_eq!(ids(&report["waves"][0]["tasks"]), ["pay/T001"]);
    assert_eq!(ids(&report["blocked"]), ["shop/T001", "shop/T002"]);
}

// [test:project-plan/fr-007#1]
#[test]
fn everybody_gets_the_same_answer_from_the_files() {
    let project = shop();
    project.write("src/deep/a.rs", "");
    for command in ["ready", "waves"] {
        for format in [&[][..], &["--json"]] {
            let args = [&["tasks", command, "--all"], format].concat();
            let expected = project.run(&args).assert_code(0).stdout().to_string();
            // Git and a network are not needed, and neither is an active feature
            let env = [
                ("PATH", ""),
                ("SPECIFY_FEATURE_DIRECTORY", "specs/002-shop"),
            ];
            let other = project.run_in_with_env("src/deep", &args, &env);
            assert_eq!(other.assert_code(0).stdout(), expected);
        }
    }
    assert!(!project.path().join(".specknit").exists());
    // a list that names no other feature looks at none
    project.write("specs/002-shop/tasks.md", b"\xff");
    one(&project, "ready", "login", 0);
}

// [test:project-plan/fr-009#1]
#[test]
fn the_template_and_the_skill_explain_the_form() {
    let project = Sandbox::initialized();
    for file in [
        ".specify/templates/tasks-template.md",
        ".claude/skills/specknit-tasks/SKILL.md",
    ] {
        let text = project.read(file);
        assert!(text.contains("depends on login/T001"), "{file}");
    }
    let skill = project.read(".claude/skills/specknit-tasks/SKILL.md");
    assert!(skill.contains("specknit tasks waves --all"));
}
