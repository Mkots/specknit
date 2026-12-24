//! `specknit tasks ready`, `waves` and `graph`.

mod common;

use common::Sandbox;
use serde_json::{Value, json};

const TASKS: &str = "specs/001-shop/tasks.md";
/// The list of issue 54.
const CONTRACT: &str = "\
- [ ] T001 Write the contract in contracts/shop.md
- [ ] T002 [P] Serve it in src/server.rs (depends on T001)
- [ ] T003 [P] Call it in src/client.rs (depends on T001)
- [ ] T004 Try both in tests/shop.rs (depends on T002, T003)
";

/// A project whose only feature has these tasks, by default in one phase.
fn project(tasks: &str) -> Sandbox {
    let project = Sandbox::new();
    project.write(".specify/feature.json", "{}\n");
    project.write(
        "specs/001-shop/spec.md",
        "# Shop\n\n`req:shop/fr-001#2`\n\nThe shop MUST open.\n",
    );
    set(&project, tasks);
    project
}

fn set(project: &Sandbox, tasks: &str) {
    let phase = if tasks.contains("## ") {
        ""
    } else {
        "## Phase 1: All\n\n"
    };
    project.write(TASKS, format!("# Tasks: Shop\n\n{phase}{tasks}"));
}

#[track_caller]
fn plan(project: &Sandbox, command: &str, code: i32) -> Value {
    let args = ["tasks", command, "--feature", "shop", "--json"];
    project.run(&args).assert_code(code).json()
}

fn ids(tasks: &Value) -> Vec<&str> {
    let tasks = tasks.as_array().unwrap().iter();
    tasks.map(|task| task["id"].as_str().unwrap()).collect()
}

/// The tasks of each wave.
#[track_caller]
fn waves(tasks: &str) -> Vec<String> {
    let report = plan(&project(tasks), "waves", 0);
    let waves = report["waves"].as_array().unwrap().iter();
    waves.map(|wave| ids(&wave["tasks"]).join(" ")).collect()
}

/// The kinds, tasks and messages of what a broken plan reports.
#[track_caller]
fn problems(tasks: &str) -> Vec<(String, String, String)> {
    let project = project(tasks);
    let ready = plan(&project, "ready", 1);
    let waves = plan(&project, "waves", 1);
    let graph = plan(&project, "graph", 1);
    assert_eq!(ready["ok"], false);
    for (report, field) in [(&ready, "ready"), (&waves, "waves")] {
        assert_eq!(report.get(field), None, "{report}");
        assert_eq!(report["problems"], graph["problems"]);
    }
    findings(&ready["problems"])
}

fn findings(findings: &Value) -> Vec<(String, String, String)> {
    let findings = findings.as_array().unwrap().iter();
    let findings = findings.map(|finding| {
        let text = |field: &str| finding[field].as_str().unwrap().to_string();
        (
            text("kind"),
            ids(&finding["tasks"]).join(" "),
            text("message"),
        )
    });
    findings.collect()
}

// [test:task-graph/fr-001#1]
#[test]
fn prerequisites_are_read_from_the_text_only() {
    let project = project(
        "- [ ] T001 [P] Open in src/a.rs (`req:shop/fr-001#2`)\n\
         - [ ] T002 [P] Close in src/b.rs (depends on T001) (`req:shop/fr-001#2`)\n\
         - [ ] T003 [P] Sell in src/c.rs per FR-001\n",
    );
    let args = ["context", "--feature", "shop", "--json"];
    let context = project.run(&args).assert_code(0).json();
    let task = &context["tasks"][1];
    assert_eq!(task["prerequisites"], json!(["T001"]));
    assert_eq!(task["files"], json!(["src/b.rs"]));
    assert_eq!(task["requirements"][0]["id"], "req:shop/fr-001");
    assert_eq!(context["warnings"], json!([]));
    // the same requirement does not make T003 wait
    let ready = plan(&project, "ready", 0);
    assert_eq!(ids(&ready["ready"]), ["T001", "T003"]);
}

// [test:task-graph/fr-002#1]
mod order {
    use super::*;

    #[test]
    fn tasks_without_a_marker_are_barriers_in_their_phase() {
        let tasks = "\
- [ ] T001 [P] a.rs/1.rs
- [ ] T002 [P] a.rs/2.rs
- [ ] T003 a.rs/3.rs
- [ ] T004 [P] a.rs/4.rs
- [ ] T005 [P] a.rs/5.rs
- [ ] T006 a.rs/6.rs
";
        let expected = ["T001 T002", "T003", "T004 T005", "T006"];
        assert_eq!(waves(tasks), expected);
        // a list without phases
        let project = project(tasks);
        project.write(TASKS, tasks);
        let report = plan(&project, "waves", 0);
        assert_eq!(report["waves"].as_array().unwrap().len(), 4);
    }

    #[test]
    fn phases_run_in_order_except_for_different_stories() {
        let tasks = "\
## Phase 1: Setup
- [ ] T001 [P] Set up src/setup.rs
## Phase 2: User Story 1
- [ ] T002 [P] [US1] Write src/one.rs
- [ ] T003 [US1] Write src/one_more.rs
## Phase 3: User Story 2
- [ ] T004 [P] [US2] Write src/two.rs
## Phase 4: Polish
- [ ] T005 [P] Write docs/shop.md
";
        assert_eq!(waves(tasks), ["T001", "T002 T004", "T003", "T005"]);
        let graph = plan(&project(tasks), "graph", 0);
        let needs = |index: usize| {
            let needs = graph["tasks"][index]["needs"].as_array().unwrap().iter();
            let needs = needs.map(|need| format!("{} {}", need["id"], need["because"]));
            needs.collect::<Vec<_>>().join(", ").replace('"', "")
        };
        assert_eq!(needs(2), "T002 sequence");
        assert_eq!(needs(3), "T001 phase");
        assert_eq!(needs(4), "T003 phase, T004 phase");

        // the same story waits for its earlier phase, here and in the context
        let tasks = tasks.replace("US2", "US1");
        assert_eq!(waves(&tasks), ["T001", "T002", "T003", "T004", "T005"]);
        let args = ["context", "--feature", "shop", "--task", "T004", "--json"];
        let context = project(&tasks).run(&args).assert_code(0).json();
        let phases = context["warnings"].as_array().unwrap().iter();
        let phases: Vec<_> = phases.map(|warning| &warning["phase"]).collect();
        assert_eq!(phases, ["Phase 1: Setup", "Phase 2: User Story 1"]);
    }

    #[test]
    fn a_box_checked_too_early_releases_nothing_behind_it() {
        let report = plan(
            &project("- [ ] T001 a/1.rs\n- [x] T002 a/2.rs\n- [ ] T003 a/3.rs\n"),
            "ready",
            0,
        );
        assert_eq!(ids(&report["ready"]), ["T001"]);
        assert_eq!(report["blocked"][0]["needs"][0]["id"], "T001");
    }

    #[test]
    fn a_prerequisite_may_come_later_in_the_document() {
        let tasks = "- [ ] T001 [P] a/1.rs (depends on T002)\n- [ ] T002 [P] a/2.rs\n";
        assert_eq!(waves(tasks), ["T002", "T001"]);
    }
}

// [test:task-graph/fr-003#1]
mod broken_plans {
    use super::*;

    #[track_caller]
    fn assert_only(tasks: &str, kind: &str, about: &str, message: &str) {
        let problems = problems(tasks);
        let expected = (kind.to_string(), about.to_string(), message.to_string());
        assert_eq!(problems, [expected]);
    }

    #[test]
    fn name_a_cycle_with_its_path() {
        let tasks = CONTRACT.replace("shop.md", "shop.md (depends on T004)");
        assert_only(
            &tasks,
            "cycle",
            "T001 T004 T002 T001",
            "a cycle, in which each task depends on the next one: T001 → T004 → T002 → T001",
        );
        let project = project(&tasks);
        let report = plan(&project, "ready", 1);
        let lines = report["problems"][0]["tasks"].as_array().unwrap().iter();
        let lines: Vec<_> = lines.map(|task| &task["line"]).collect();
        assert_eq!(lines, [5, 8, 6, 5]);
        let result = project.run(&["tasks", "ready", "--feature", "shop"]);
        let text = result.assert_code(1).stdout();
        assert!(text.contains("Nothing can be scheduled"), "{result}");
        assert!(text.contains("specs/001-shop/tasks.md:5  a cycle"));
    }

    #[test]
    fn name_a_prerequisite_against_the_order() {
        assert_only(
            "- [ ] T001 a/1.rs (depends on T003)\n- [ ] T002 [P] a/2.rs\n- [ ] T003 [P] a/3.rs\n",
            "contradiction",
            "T001 T003 T001",
            "T001 depends on T003, but T003 comes after T001, and not both have [P]",
        );
        assert_only(
            "## Phase 1: A\n- [ ] T001 [P] a/1.rs (depends on T002)\n\
             ## Phase 2: B\n- [ ] T002 [P] a/2.rs\n",
            "contradiction",
            "T001 T002 T001",
            "T001 depends on T002, but T002 is in a later phase than T001",
        );
    }

    #[test]
    fn name_ids_that_lead_nowhere() {
        assert_only(
            "- [ ] T001 [P] a/1.rs\n- [x] T001 [P] a/2.rs\n",
            "duplicate-id",
            "T001 T001",
            "T001 is used more than once, in lines 5, 6",
        );
        assert_only(
            "- [ ] T001 [P] a/1.rs (depends on T009)\n",
            "missing-prerequisite",
            "T001",
            "T001 depends on T009, which does not exist",
        );
        assert_only(
            "- [ ] T001 [P] a/1.rs (depends on T001)\n",
            "self-dependency",
            "T001",
            "T001 depends on itself",
        );
        let unreadable = problems(
            "- [ ] T001 a/1.rs\n- [ ] T002 a/2.rs\n- [ ] T003 [P] a/3.rs (depends on T001-T002)\n",
        );
        assert_eq!(unreadable[0].0, "unreadable-prerequisite");
        assert!(unreadable[0].2.contains("\"depends on T001-T002\""));
    }

    #[test]
    fn are_not_mistaken_for_finished_ones() {
        let empty = problems("Nothing yet.\n");
        assert_eq!(empty[0].0, "no-tasks");

        let project = Sandbox::initialized();
        let new = ["feature", "new", "Shop", "--short-name", "shop"];
        project.run(&new).assert_code(0);
        let result = project.run(&["tasks", "ready"]);
        assert!(result.assert_code(2).stderr().contains("/specknit-tasks"));
        for setup in ["plan", "tasks"] {
            project.run(&[setup, "setup"]).assert_code(0);
        }
        let result = project.run(&["tasks", "ready", "--json"]);
        let report = result.assert_code(1).json();
        let problems = findings(&report["problems"]);
        assert!(!problems.is_empty());
        assert!(problems.iter().all(|(kind, ..)| kind == "sample-task"));
    }
}

// [test:task-graph/fr-004#1]
#[test]
fn ready_waiting_blocked_and_completed_are_told_apart() {
    let project = project(CONTRACT);
    let report = plan(&project, "ready", 0);
    assert_eq!(ids(&report["ready"]), ["T001"]);
    assert_eq!(ids(&report["blocked"]), ["T002", "T003", "T004"]);

    set(
        &project,
        &CONTRACT
            .replace("[ ] T001", "[x] T001")
            .replace("[ ] T002", "[x] T002"),
    );
    let report = plan(&project, "ready", 0);
    assert_eq!(ids(&report["ready"]), ["T003"]);
    assert_eq!(report["waiting"], json!([]));
    assert_eq!(
        report["blocked"],
        json!([{
            "id": "T004", "line": 8,
            "needs": [{ "id": "T003", "line": 7, "because": "prerequisite" }],
        }])
    );
    assert_eq!(ids(&report["completed"]), ["T001", "T002"]);

    set(&project, &CONTRACT.replace("[ ]", "[x]"));
    let report = plan(&project, "ready", 0);
    assert_eq!(
        (&report["ok"], &report["ready"]),
        (&json!(true), &json!([]))
    );
    assert_eq!(report["review"], json!([]));
    let result = project.run(&["tasks", "ready", "--feature", "shop"]);
    assert!(result.assert_code(0).stdout().contains("nothing, all"));
    assert_eq!(plan(&project, "waves", 0)["waves"], json!([]));
}

// [test:task-graph/fr-005#1]
mod groups {
    use super::*;

    #[track_caller]
    fn waiting(tasks: &str) -> Value {
        plan(&project(tasks), "ready", 0)["waiting"].clone()
    }

    #[test]
    fn have_no_path_in_common() {
        let waiting = waiting(
            "- [ ] T001 [P] Edit src/shop/\n\
             - [ ] T002 [P] Edit src/shop/till.rs and src/b.rs\n\
             - [ ] T003 [P] Edit src/b.rs\n\
             - [ ] T004 [P] Edit src/c.rs\n",
        );
        // T003 shares nothing with T001, but keeps its place behind T002
        let shared = |id: &str, line: u32, path: &str| {
            let with = json!({ "id": id, "line": line });
            json!([{ "kind": "shared-path", "with": with, "path": path }])
        };
        assert_eq!(
            waiting,
            json!([
                { "id": "T002", "line": 6, "conflicts": shared("T001", 5, "src/shop/till.rs") },
                { "id": "T003", "line": 7, "conflicts": shared("T002", 6, "src/b.rs") },
            ])
        );
    }

    #[test]
    fn do_not_create_the_same_new_file_twice() {
        let tasks = "\
- [ ] T001 [P] Create config.json and src/a.rs
- [ ] T002 [P] Create config.json and src/b.rs
- [ ] T003 [P] Create other.json and src/c.rs
";
        assert_eq!(waves(tasks), ["T001 T003", "T002"]);
        assert_eq!(waiting(tasks)[0]["conflicts"][0]["path"], "config.json");
    }

    #[test]
    fn are_only_for_tasks_that_say_what_they_do() {
        let tasks = "\
- [ ] T001 [P] Edit src/a.rs
- [ ] T002 [P] Think
- [ ] T003 [P] Edit src/c.rs
";
        assert_eq!(waves(tasks), ["T001 T003", "T002"]);
        let conflict = &waiting(tasks)[0]["conflicts"][0];
        assert_eq!(conflict["kind"], "runs-alone");
        assert_eq!(
            (&conflict["alone"], &conflict["reason"]),
            (&json!("T002"), &json!("no-files"))
        );
        let words = tasks.replace("Think", "Edit src/b.rs (depends on the schema)");
        assert_eq!(waves(&words), ["T001", "T002", "T003"]);
    }
}

// [test:task-graph/fr-006#1]
#[test]
fn waves_assume_that_the_earlier_ones_succeed() {
    assert_eq!(waves(CONTRACT), ["T001", "T002 T003", "T004"]);

    let shared = CONTRACT.replace("src/client.rs", "src/server.rs");
    assert_eq!(waves(&shared), ["T001", "T002", "T003", "T004"]);
    let project = project(&shared);
    let report = plan(&project, "waves", 0);
    assert_eq!(ids(&report["waves"][1]["waiting"]), ["T003"]);
    let result = project.run(&["tasks", "waves", "--feature", "shop"]);
    let text = "later: T003 shares src/server.rs with T002";
    assert!(result.assert_code(0).stdout().contains(text), "{result}");
}

// [test:task-graph/fr-007#1]
#[test]
fn the_graph_shows_states_reasons_and_conflicts() {
    let shared = CONTRACT
        .replace("src/client.rs", "src/server.rs")
        .replace("[ ] T001", "[x] T001");
    let sandbox = project(&shared);
    let graph = plan(&sandbox, "graph", 0);
    let states = graph["tasks"].as_array().unwrap().iter();
    let states: Vec<_> = states.map(|task| &task["state"]).collect();
    assert_eq!(states, ["completed", "ready", "waiting", "blocked"]);
    assert_eq!(graph["conflicts"][0]["path"], "src/server.rs");

    // a broken plan can be looked at, but does not pass
    let cycle = CONTRACT.replace("shop.md", "shop.md (depends on T004)");
    let graph = plan(&project(&cycle), "graph", 1);
    assert_eq!(graph["tasks"][0]["needs"][0]["id"], "T004");
    assert_eq!(graph["problems"][0]["kind"], "cycle");
}

// [test:task-graph/fr-011#1]
#[test]
fn the_diagram_shows_the_graph() {
    let shared = CONTRACT
        .replace("src/client.rs", "src/server.rs")
        .replace("[ ] T001", "[x] T001")
        .replace("Try both", "Try \"both\"");
    let sandbox = project(&shared);
    let mermaid = ["tasks", "graph", "--feature", "shop", "--mermaid"];
    let result = sandbox.run(&mermaid);
    let diagram = result.assert_code(0).stdout();
    assert!(diagram.starts_with("flowchart LR\n    subgraph p0[\"Phase 1: All\"]\n"));
    for line in [
        "    n0 --> n1\n",
        "    n1 --> n3\n",
        "    n1 x--x|\"src/server.rs\"| n2\n",
    ] {
        assert!(diagram.contains(line), "{line}{result}");
    }
    assert!(diagram.contains("<br>#91;P#93; Serve it in src/server.rs"));
    assert!(diagram.contains("Try #34;both#34; in"), "{result}");
    let both = [&mermaid[..], &["--json"]].concat();
    sandbox.run(&both).assert_code(2);

    let cycle = CONTRACT.replace("shop.md", "shop.md (depends on T004)");
    let result = project(&cycle).run(&mermaid);
    let diagram = result.assert_code(1).stdout();
    assert!(diagram.contains("    n3 --> n0\n"), "{result}");
    assert!(result.stderr().contains("a cycle"), "{result}");
}

// [test:task-graph/fr-008#1]
#[test]
fn doubtful_places_are_pointed_out() {
    let project = project(
        "- [ ] T001 a/1.rs (`req:shop/fr-001#1`)\n\
         - [x] T002 a/2.rs (depends on T001) (`req:shop/fr-009#1`)\n\
         - [ ] T003 a/3.rs (depends on the weather)\n\
         - [ ] Clean up\n",
    );
    let report = plan(&project, "ready", 0);
    let review = findings(&report["review"]);
    let review: Vec<_> = review
        .iter()
        .map(|(kind, about, _)| format!("{kind}: {about}"))
        .collect();
    assert_eq!(
        review,
        [
            "requirement-reference: T001",
            "inconsistent-completion: T002 T001",
            "requirement-reference: T002",
            "prerequisite-in-words: T003",
            "no-id: ",
        ]
    );
    assert_eq!(report["review"][4]["line"], 8);
    let result = project.run(&["tasks", "waves", "--feature", "shop"]);
    let text = "T001 refers to req:shop/fr-001#1, but the spec has req:shop/fr-001#2";
    assert!(result.assert_code(0).stdout().contains(text), "{result}");
}

// [test:task-graph/fr-009#1]
#[test]
fn every_directory_gives_the_same_answer_from_the_files() {
    let project = project(CONTRACT);
    project.write("src/deep/a.rs", "");
    project.write(
        ".specify/feature.json",
        "{\"feature_directory\":\"specs/001-shop\"}\n",
    );
    let before = project.read(TASKS);
    for command in ["ready", "waves", "graph"] {
        for format in [&["--json"][..], &[]] {
            let args = [&["tasks", command][..], format].concat();
            let root = project.run(&args);
            root.assert_code(0);
            let deep = project.run_in("src/deep", &args);
            assert_eq!(root.stdout(), deep.stdout());
            assert!(root.stdout().contains("specs/001-shop"), "{root}");
        }
    }
    assert_eq!(project.read(TASKS), before);
    // nothing is remembered
    set(&project, &CONTRACT.replace("[ ] T001", "[x] T001"));
    let report = plan(&project, "ready", 0);
    assert_eq!(ids(&report["ready"]), ["T002", "T003"]);
}
