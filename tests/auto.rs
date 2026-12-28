//! `specknit auto`: the decisions of the loop, without its agents.

mod common;

use common::example::{commit, git};
use common::{CliResult, Sandbox, field, tag};
use serde_json::{Value, json};

const SPEC: &str = "specs/001-shop/spec.md";
const TASKS: &str = "specs/001-shop/tasks.md";
const RECORD: &str = ".specify/auto/001-shop/record.json";
/// T002 and T003 run together after T001, and T004 needs both.
const LIST: &str = "\
# Tasks: Shop

## Phase 1: All

- [ ] T001 Write the contract in docs/shop.txt
- [ ] T002 [P] Serve it in src/server.rs (depends on T001) (`req:shop/fr-001#1`)
- [ ] T003 [P] Call it in src/client.rs (depends on T001)
- [ ] T004 Try both in tests/shop.rs (depends on T002, T003)
";

struct Shop {
    project: Sandbox,
    controller: u64,
}

/// The requirement of the shop.
fn spec(statement: &str) -> String {
    format!(
        "# Shop\n\n### FR-001: Open\n\n`req:shop/fr-001#1`\n\n{statement}\n\nNeeds: impl, test\n"
    )
}

fn unstarted(tasks: &str) -> Shop {
    let project = Sandbox::new();
    project.write(".specify/feature.json", "{}\n");
    project.write(SPEC, spec("The shop MUST open."));
    project.write("specs/001-shop/plan.md", "# Plan\n");
    project.write(TASKS, tasks);
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);
    Shop {
        project,
        controller: 1,
    }
}

/// A run at its beginning.
fn started(tasks: &str) -> Shop {
    let shop = unstarted(tasks);
    shop.run(&["start"]).assert_code(0);
    shop
}

/// A run where T001 is accepted.
fn with_contract() -> Shop {
    let shop = started(LIST);
    shop.accept("T001", "docs/shop.txt");
    shop
}

impl Shop {
    #[track_caller]
    fn run(&self, args: &[&str]) -> CliResult {
        let feature = ["--feature", "shop", "--json"];
        self.project.run(&[&["auto"], args, &feature].concat())
    }

    /// Run a command that needs the number of the controller.
    #[track_caller]
    fn control(&self, args: &[&str]) -> CliResult {
        let controller = self.controller.to_string();
        self.run(&[args, &["--controller", &controller]].concat())
    }

    #[track_caller]
    fn begin(&self, tasks: &[&str]) -> Value {
        self.control(&[&["begin"], tasks].concat())
            .assert_code(0)
            .json()
    }

    #[track_caller]
    fn pass(&self, task: &str) -> CliResult {
        let args = [
            "pass",
            task,
            "--check",
            "cargo test: ok",
            "--no-failing-test",
            "it is text",
        ];
        let review = ["--review", "no findings", "--reviewer", "independent"];
        self.control(&[&args[..], &review].concat())
    }

    #[track_caller]
    fn fail(&self, task: &str) -> String {
        let args = [
            "fail",
            task,
            "--reason",
            "no error path",
            "--evidence",
            "server.rs:1",
        ];
        let note = self.control(&args).assert_code(0).json();
        note["message"].as_str().unwrap().to_string()
    }

    /// Begin a task, write a file, and accept it.
    #[track_caller]
    fn accept(&self, task: &str, file: &str) {
        self.begin(&[task]);
        self.project.write(file, format!("{task}\n"));
        self.pass(task).assert_code(0);
    }

    #[track_caller]
    fn status(&self) -> Value {
        self.run(&["status"]).json()
    }

    /// The next step and the offered tasks.
    #[track_caller]
    fn next(&self) -> String {
        let status = self.status();
        let next = status["next"].as_str().unwrap();
        [&[next], &field(&status["offered"], "id")[..]]
            .concat()
            .join(" ")
    }

    /// The reasons for a stop.
    #[track_caller]
    fn stopped(&self) -> String {
        let status = self.run(&["status"]).assert_code(1).json();
        assert_eq!(status["next"], "stop");
        status["reasons"].to_string()
    }

    #[track_caller]
    fn resume(&mut self, args: &[&str]) -> Value {
        let resumed = self.run(&[&["resume"], args].concat()).json();
        self.controller = resumed["controller"].as_u64().expect("it goes on");
        resumed
    }

    /// Append to a file.
    #[track_caller]
    fn append(&self, file: &str, text: &str) {
        let before = self.project.read(file);
        self.project.write(file, before + text);
    }
}

// [test:auto/fr-001#1]
mod start {
    use super::*;

    /// The messages of the blockers. Nothing was written.
    #[track_caller]
    fn blockers(shop: &Shop) -> String {
        let blocked = shop.run(&["start"]).assert_code(1).json();
        assert!(!shop.project.path().join(".specify/auto").exists());
        for blocker in blocked["blockers"].as_array().unwrap() {
            assert_ne!(blocker["needed"], "");
        }
        field(&blocked["blockers"], "message").join("\n")
    }

    #[test]
    fn each_gap_in_the_documents_is_named() {
        let shop = unstarted(LIST);
        std::fs::remove_file(shop.project.path().join("specs/001-shop/plan.md")).unwrap();
        shop.append(
            SPEC,
            "\n[NEEDS CLARIFICATION: on Sundays?]\n\n Needs: impl\n",
        );
        shop.append(TASKS, "- [ ] T004 Again per `req:shop/fr-009#1`\n");
        let blockers = blockers(&shop);
        for expected in [
            "plan.md does not exist",
            "open question in specs/001-shop/spec.md:11",
            "`specknit lint` fails",
            "T004 is used more than once",
            "req:shop/fr-009",
        ] {
            assert!(blockers.contains(expected), "{expected}\n{blockers}");
        }
    }

    #[test]
    fn only_the_user_can_accept_an_unfinished_checklist() {
        let shop = unstarted(LIST);
        shop.project
            .write("specs/001-shop/checklists/ux.md", "- [x] a\n- [ ] b\n");
        assert!(blockers(&shop).contains("checklists/ux.md has 1 open items"));
        shop.run(&["start", "--accept-checklists"]).assert_code(0);
    }

    #[test]
    fn approvals_have_to_exist_and_to_survive_a_check_mark() {
        let shop = unstarted(LIST);
        // the public key from the manual of minisign, no secret
        let key = "RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3"; // betterleaks:allow
        shop.project.write(
            "specknit.toml",
            format!(
                "[approvals]\nenabled = true\nproject = \"shop\"\n\n[approvals.keys]\nana = \
                 \"{key}\"\n\n[[approvals.rules]]\npaths = [\"specs/**\"]\nsigners = [\"ana\"]\n"
            ),
        );
        let blockers = blockers(&shop);
        assert!(
            blockers.contains("approval: specs/001-shop/spec.md"),
            "{blockers}"
        );
        assert!(
            blockers.contains("each check mark would break"),
            "{blockers}"
        );
    }

    #[test]
    fn a_project_without_git_cannot_run_it() {
        let shop = unstarted(LIST);
        std::fs::remove_dir_all(shop.project.path().join(".git")).unwrap();
        let result = shop.run(&["start"]);
        assert!(
            result.assert_code(2).stderr().contains("Git repository"),
            "{result}"
        );
    }
}

// [test:auto/fr-002#1]
#[test]
fn the_record_is_local_and_has_one_controller() {
    let mut shop = started(LIST);
    let status = shop.project.run_program("git", &["status", "--porcelain"]);
    assert_eq!(status.stdout(), "");
    shop.begin(&["T001"]);

    let resumed = shop.resume(&[]);
    assert_eq!(resumed["controller"], 2);
    let before = shop.project.read(RECORD);
    shop.controller = 1;
    let refused = shop.control(&["begin", "T001"]);
    assert!(
        refused.assert_code(2).stderr().contains("replaced by 2"),
        "{refused}"
    );
    assert_eq!(shop.project.read(RECORD), before);
}

// [test:auto/fr-015#1]
#[test]
fn an_unfinished_run_is_given_up_only_on_request() {
    let shop = with_contract();
    let before = shop.project.read(RECORD);
    let again = shop.run(&["start"]);
    assert!(
        again.assert_code(2).stderr().contains("unfinished run"),
        "{again}"
    );
    assert_eq!(shop.project.read(RECORD), before);

    shop.run(&["start", "--discard"]).assert_code(0);
    let status = shop.status();
    assert_eq!(status["attempts"], json!([]));
    assert_eq!(status["done_before"], json!(["T001"]));
    let previous = RECORD.replace("record.json", "previous.json");
    assert_eq!(shop.project.read(previous), before);
    // the controller of the former run is none of the new one
    assert_eq!(status["controller"], 2);
    let refused = shop.control(&["begin", "T002"]);
    assert!(
        refused.assert_code(2).stderr().contains("replaced by 2"),
        "{refused}"
    );
    // a record that cannot be read is no reason to begin anew silently
    shop.project.write(RECORD, "{");
    shop.run(&["status"]).assert_code(2);
    shop.run(&["start"]).assert_code(2);
    shop.run(&["start", "--discard"]).assert_code(0);
}

// [test:auto/fr-016#1]
#[test]
fn commands_name_the_feature_and_do_not_fail_silently() {
    let shop = unstarted(LIST);
    // no feature is active here
    shop.project.run(&["auto", "start"]).assert_code(2);
    for args in [
        &["status"][..],
        &["resume"],
        &["inspect", "T001"],
        &["begin", "T001", "--controller", "1"],
        &["finish", "--tests", "ok", "--controller", "1"],
    ] {
        let result = shop.run(args);
        assert!(
            result.assert_code(2).stderr().contains("has no run"),
            "{result}"
        );
    }
    let mut shop = shop;
    for name in ["shop", "001-shop", "specs/001-shop"] {
        let start = ["auto", "start", "--discard", "--feature", name];
        shop.project.run(&start).assert_code(0);
    }
    shop.controller = 3;
    for command in ["pass", "fail", "widen", "reopen"] {
        shop.control(&[command, "T001"]).assert_code(2);
    }
    let result = shop.control(&["fail", "T001", "--reason", "a", "--evidence", "b"]);
    assert!(
        result
            .assert_code(2)
            .stderr()
            .contains("T001 is not running"),
        "{result}"
    );
}

// [test:auto/fr-003#1]
mod next_step {
    use super::*;

    #[test]
    fn it_follows_the_tasks_and_writes_nothing() {
        let shop = started(LIST);
        let before = shop.project.read(RECORD);
        assert_eq!(shop.next(), "start T001");
        assert_eq!(shop.project.read(RECORD), before);
        shop.begin(&["T001"]);
        assert_eq!(shop.next(), "wait");
        let refused = shop.control(&["begin", "T001"]);
        assert!(
            refused.assert_code(2).stderr().contains("it is running"),
            "{refused}"
        );
        shop.pass("T001").assert_code(0);
        assert_eq!(shop.next(), "start T002 T003");
        let refused = shop.control(&["begin", "T002", "T004"]);
        assert!(
            refused
                .assert_code(2)
                .stderr()
                .contains("T004 cannot start"),
            "{refused}"
        );
        assert_eq!(shop.status()["running"], json!([]));
        shop.begin(&["T003"]);
        assert_eq!(shop.next(), "start T002");
    }

    #[test]
    fn tasks_that_conflict_with_a_running_one_wait() {
        let shop = started(
            "# Tasks\n\n- [ ] T001 [P] Write src/a.rs\n- [ ] T002 [P] Write src/b.rs\n\
             - [ ] T003 [P] Write src/a.rs again\n- [ ] T004 [P] Write src/c.rs\n",
        );
        assert_eq!(shop.next(), "start T001 T002 T004");
        shop.begin(&["T001"]);
        shop.accept("T002", "src/b.rs");
        assert_eq!(shop.next(), "start T004");
        let status = shop.status();
        assert_eq!(status["waiting"][0]["id"], "T003");
        assert_eq!(status["waiting"][0]["conflicts"][0]["path"], "src/a.rs");
    }

    #[test]
    fn a_limit_holds_across_groups() {
        let shop = unstarted(LIST);
        shop.run(&["start", "--max-parallel", "1"]).assert_code(0);
        shop.accept("T001", "docs/shop.txt");
        assert_eq!(shop.next(), "start T002");
        shop.begin(&["T002"]);
        assert_eq!(shop.next(), "wait");
        shop.control(&["begin", "T003"]).assert_code(2);
    }

    #[test]
    fn a_broken_plan_stops_the_run() {
        let shop = started(LIST);
        shop.append(TASKS, "- [ ] T004 Again\n");
        assert!(shop.stopped().contains("T004 is used more than once"));
    }
}

// [test:auto/fr-004#1]
#[test]
fn an_attempt_is_compared_with_the_tree_at_its_beginning() {
    let shop = unstarted(LIST);
    shop.project.write("src/server.rs", "committed\n");
    shop.project.write("gone.txt", "gone\n");
    commit(&shop.project);
    shop.project
        .write("src/server.rs", "committed\nby the user\n");
    std::fs::remove_file(shop.project.path().join("gone.txt")).unwrap();
    shop.project.write("notes.txt", "untracked\n");
    shop.run(&["start"]).assert_code(0);
    shop.accept("T001", "docs/shop.txt");
    let begun = shop.begin(&["T002"]);
    assert_eq!(begun["tasks"][0]["user_files"], json!(["src/server.rs"]));
    assert_eq!(
        begun["tasks"][0]["requirements"],
        json!(["req:shop/fr-001#1"])
    );

    let git_before = shop.project.run_program("git", &["status", "--porcelain"]);
    let inspected = shop.run(&["inspect", "T002"]).assert_code(0).json();
    assert_eq!(inspected["changed"], json!([]));
    shop.append("src/server.rs", "by the worker\n");
    let inspect = || {
        shop.run(&["inspect", "T002", "--diff"])
            .assert_code(0)
            .json()
    };
    let inspected = inspect();
    let diff = inspected["diffs"]["src/server.rs"].as_str().unwrap();
    assert!(
        diff.contains("+by the worker") && !diff.contains("+by the user"),
        "{diff}"
    );
    assert_eq!(inspected["user_files"], json!(["src/server.rs"]));
    let git_after = shop.project.run_program("git", &["status", "--porcelain"]);
    assert_eq!(git_before.stdout(), git_after.stdout());

    // a commit in between makes no difference
    commit(&shop.project);
    assert_eq!(inspect(), inspected);
}

// [test:auto/fr-005#1]
mod scope {
    use super::*;

    #[track_caller]
    fn out_of_scope(shop: &Shop, task: &str) -> Vec<String> {
        let inspected = shop.run(&["inspect", task]).json();
        let paths = field(&inspected["out_of_scope"], "path");
        paths.into_iter().map(str::to_string).collect()
    }

    #[test]
    fn a_file_that_no_task_names_prevents_the_acceptance() {
        let shop = with_contract();
        shop.begin(&["T002", "T003"]);
        shop.project.write("src/server.rs", "2\n");
        shop.project.write("src/client.rs", "3\n");
        shop.project.write("src/lib.rs", "?\n");
        assert_eq!(out_of_scope(&shop, "T002"), ["src/lib.rs"]);
        let refused = shop.pass("T002");
        refused.assert_code(1);
        assert!(!shop.project.read(TASKS).contains("[x] T002"));

        let widen = |task, path| shop.control(&["widen", task, "--path", path, "--reason", "why"]);
        let other = widen("T002", "src/client.rs");
        assert!(
            other.assert_code(2).stderr().contains("scope of T003"),
            "{other}"
        );
        widen("T002", "src/lib.rs").assert_code(0);
        shop.pass("T002").assert_code(0);
        // what T002 explains is no problem of T003
        shop.pass("T003").assert_code(0);
        let attempt = &shop.status()["attempts"][1];
        assert_eq!(
            attempt["widened"],
            json!([{"path": "src/lib.rs", "reason": "why"}])
        );
    }

    #[test]
    fn a_file_that_was_added_is_taken_like_a_named_one() {
        let shop = with_contract();
        shop.begin(&["T002"]);
        let widen = [
            "widen",
            "T002",
            "--path",
            "src/client.rs",
            "--reason",
            "why",
        ];
        shop.control(&widen).assert_code(0);
        assert_eq!(shop.next(), "wait");
        let waiting = &shop.status()["waiting"][0];
        assert_eq!(waiting["id"], "T003");
        assert_eq!(waiting["conflicts"][0]["path"], "src/client.rs");
        shop.control(&["begin", "T003"]).assert_code(2);
        // also for the next attempt, which keeps the file
        shop.project.write("src/client.rs", "2\n");
        shop.fail("T002");
        assert_eq!(shop.next(), "start T002");
    }

    #[test]
    fn rules_and_permissions_are_out_of_reach() {
        let shop = started("# Tasks\n\n- [ ] T001 Tidy up everything\n");
        shop.begin(&["T001"]);
        let files = [
            ".claude/settings.json",
            ".specify/x.md",
            "specknit.toml",
            SPEC,
        ];
        for file in files {
            shop.project.write(file, "");
            let args = ["widen", "T001", "--path", file, "--reason", "why"];
            shop.control(&args).assert_code(2);
        }
        // the task names no file, so that others are fine
        shop.project.write("src/any.rs", "");
        assert_eq!(out_of_scope(&shop, "T001"), files);
        assert_eq!(
            field(&shop.run(&["inspect", "T001"]).json()["changed"], "path"),
            ["src/any.rs"]
        );
    }

    #[test]
    fn an_edit_of_the_user_during_the_run_stays_theirs() {
        let shop = started(LIST);
        shop.begin(&["T001"]);
        shop.project.write("docs/shop.txt", "1\n");
        shop.project.write("todo.txt", "mine\n");
        assert_eq!(out_of_scope(&shop, "T001"), ["todo.txt"]);
        shop.control(&["keep", "todo.txt"]).assert_code(0);
        shop.pass("T001").assert_code(0);
        assert_eq!(shop.project.read("todo.txt"), "mine\n");
        // and a worker may not change it either
        shop.begin(&["T002"]);
        shop.append("todo.txt", "a worker\n");
        assert_eq!(out_of_scope(&shop, "T002"), ["todo.txt"]);
    }
}

// [test:auto/fr-006#1]
mod acceptance {
    use super::*;

    #[test]
    fn it_needs_evidence_and_checks_one_box() {
        let shop = started(&LIST.replace("- [ ] T004", "* [ ]  T004"));
        shop.begin(&["T001"]);
        let given = [
            "--check",
            "ok",
            "--review",
            "ok",
            "--reviewer",
            "same-session",
        ];
        let without = |left_out: usize| {
            let mut args = vec!["pass", "T001"];
            args.extend(
                given
                    .chunks(2)
                    .enumerate()
                    .filter(|(i, _)| *i != left_out)
                    .flat_map(|(_, c)| c),
            );
            args
        };
        for left_out in 0..3 {
            let args = [&without(left_out)[..], &["--no-failing-test", "text"]].concat();
            shop.control(&args).assert_code(2);
        }
        shop.control(&without(3)).assert_code(2);
        shop.control(&[&without(3)[..], &["--failing-test", " "]].concat())
            .assert_code(2);
        assert!(!shop.project.read(TASKS).contains("[x]"));

        let before = shop.project.read(TASKS);
        shop.control(&[&without(3)[..], &["--failing-test", "it failed"]].concat())
            .assert_code(0);
        assert_eq!(
            shop.project.read(TASKS),
            before.replace("[ ] T001", "[x] T001")
        );
        let text = shop.project.run(&["auto", "status", "--feature", "shop"]);
        assert!(text.stdout().contains("NOT independent"), "{text}");
        shop.pass("T001").assert_code(2);
    }

    #[test]
    fn a_requirement_that_changed_in_between_prevents_it() {
        let shop = with_contract();
        shop.begin(&["T002"]);
        shop.project.write("src/server.rs", "2\n");
        shop.project.write(SPEC, spec("The shop MUST open at 9."));
        let refused = shop.pass("T002").assert_code(1).json();
        let problems = refused["problems"].to_string();
        assert!(problems.contains("req:shop/fr-001 changed"), "{problems}");
    }
}

// [test:auto/fr-007#1]
mod failures {
    use super::*;

    #[test]
    fn a_task_is_set_aside_after_the_limit_and_the_others_go_on() {
        let mut shop = with_contract();
        for attempt in 1..=3 {
            let begun = shop.begin(&["T002"]);
            assert_eq!(
                begun["tasks"][0]["earlier"].as_array().unwrap().len(),
                attempt - 1
            );
            shop.project.write("src/server.rs", format!("{attempt}\n"));
            let note = shop.fail("T002");
            assert_eq!(note.contains("set aside"), attempt == 3, "{note}");
        }
        assert_eq!(shop.next(), "start T003");
        shop.accept("T003", "src/client.rs");
        assert!(
            shop.stopped()
                .contains("T002 is set aside: 3 attempts failed")
        );
        assert_eq!(shop.status()["blocked"][0]["id"], "T004");
        shop.control(&["begin", "T002"]).assert_code(2);

        // an ordinary resumption changes nothing about it
        shop.resume(&[]);
        assert!(shop.stopped().contains("T002"));
        shop.resume(&["--retry", "T002"]);
        assert_eq!(shop.next(), "start T002");
        shop.accept("T002", "src/server.rs");
        assert_eq!(shop.next(), "start T004");
    }

    #[test]
    fn no_attempt_follows_one_that_changed_nothing() {
        let shop = with_contract();
        shop.begin(&["T002"]);
        shop.project.write("src/server.rs", "same\n");
        assert!(shop.fail("T002").contains("can be tried again"));
        shop.begin(&["T002"]);
        assert!(
            shop.fail("T002")
                .contains("left the files as the one before")
        );
        assert_eq!(shop.next(), "start T003");
    }
}

// [test:auto/fr-008#1]
mod resume {
    use super::*;

    #[test]
    fn running_attempts_end_without_counting() {
        let mut shop = with_contract();
        for _ in 0..4 {
            shop.begin(&["T002"]);
            shop.project.write("src/server.rs", "half\n");
            shop.project.write("stray.txt", "?\n");
            let resumed = shop.resume(&[]);
            assert_eq!(resumed["interrupted"], json!(["T002"]));
            assert_eq!(resumed["unexplained"], json!(["stray.txt"]));
        }
        assert_eq!(shop.next(), "start T002 T003");
        assert_eq!(shop.project.read("src/server.rs"), "half\n");
        // the change of the interrupted attempt still belongs to the task
        shop.begin(&["T002"]);
        let inspected = shop.run(&["inspect", "T002"]).assert_code(1).json();
        assert_eq!(field(&inspected["changed"], "path"), ["src/server.rs"]);
        assert_eq!(field(&inspected["out_of_scope"], "path"), ["stray.txt"]);
    }

    #[test]
    fn edits_after_a_failure_are_named() {
        let mut shop = with_contract();
        shop.begin(&["T002"]);
        shop.project.write("src/server.rs", "worker\n");
        shop.fail("T002");
        assert_eq!(shop.resume(&[])["edited_since"], json!([]));
        shop.append("src/server.rs", "user\n");
        assert_eq!(shop.resume(&[])["edited_since"], json!(["src/server.rs"]));
        assert_eq!(shop.project.read("src/server.rs"), "worker\nuser\n");
    }

    #[test]
    fn an_acceptance_that_was_cut_off_is_completed() {
        let mut shop = with_contract();
        // as if the process had ended between the record and the box
        let tasks = shop.project.read(TASKS).replace("[x]", "[ ]");
        shop.project.write(TASKS, tasks);
        let record = shop.project.read(RECORD);
        assert!(record.contains("\"marked\": true"));
        shop.project.write(
            RECORD,
            record.replace("\"marked\": true", "\"marked\": false"),
        );
        assert_eq!(shop.resume(&[])["marked"], json!(["T001"]));
        assert!(shop.project.read(TASKS).contains("[x] T001"));
        assert_eq!(shop.next(), "start T002 T003");
    }

    #[test]
    fn it_checks_the_feature_again() {
        let shop = with_contract();
        shop.append(SPEC, "\n[NEEDS CLARIFICATION: on Sundays?]\n");
        let before = shop.project.read(RECORD);
        shop.run(&["resume"]).assert_code(1);
        assert_eq!(shop.project.read(RECORD), before);
    }
}

// [test:auto/fr-009#1]
mod outdated {
    use super::*;

    /// A run whose tasks are all accepted.
    fn accepted() -> Shop {
        let shop = with_contract();
        shop.accept("T002", "src/server.rs");
        shop.accept("T003", "src/client.rs");
        shop.accept("T004", "tests/shop.rs");
        assert_eq!(shop.next(), "converge");
        shop
    }

    #[test]
    fn a_changed_requirement_or_file_asks_for_another_look() {
        let shop = accepted();
        shop.project.write(SPEC, spec("The shop MUST open at 9."));
        shop.append("src/client.rs", "user\n");
        let status = shop.status();
        assert_eq!(status["next"], "recheck");
        let expected = json!([
            {"task": "T002", "reasons": ["req:shop/fr-001 changed since"]},
            {"task": "T003", "reasons": ["src/client.rs changed since"]},
        ]);
        assert_eq!(status["recheck"], expected);
        shop.control(&["converge"]).assert_code(2);

        for task in ["T002", "T003"] {
            shop.control(&["reopen", task, "--reason", "it changed"])
                .assert_code(0);
        }
        assert!(shop.project.read(TASKS).contains("[ ] T002"));
        assert_eq!(shop.next(), "start T002 T003");
        shop.begin(&["T002", "T003"]);
        shop.pass("T002").assert_code(0);
        shop.pass("T003").assert_code(0);
        assert_eq!(shop.next(), "converge");
        // the second look changed nothing, and the file is still watched
        shop.append("src/client.rs", "user again\n");
        assert_eq!(shop.next(), "recheck");
    }

    #[test]
    fn a_box_without_an_acceptance_stops_the_run() {
        let mut shop = with_contract();
        let checked = shop.project.read(TASKS).replace("[ ] T003", "[x] T003");
        shop.project.write(TASKS, &checked);
        assert!(shop.stopped().contains("T003 is checked"));
        shop.resume(&[]);
        assert!(shop.stopped().contains("T003 is checked"));
        shop.resume(&["--confirm", "T003"]);
        assert_eq!(shop.next(), "start T002");
        assert_eq!(shop.status()["done_before"], json!(["T003"]));
    }
}

const ONE: &str = "# Tasks\n\n- [ ] T001 Open in src/a.rs (`req:shop/fr-001#1`)\n";

/// A run whose only task is accepted, with a clean trace.
fn one_done() -> Shop {
    let shop = started(ONE);
    shop.begin(&["T001"]);
    let tags = [tag("impl:shop/fr-001#1"), tag("test:shop/fr-001#1")];
    shop.project.write("src/a.rs", tags.concat());
    shop.pass("T001").assert_code(0);
    shop
}

// [test:auto/fr-010#1]
mod convergence {
    use super::*;

    #[test]
    fn a_round_is_recorded_once_and_the_number_is_limited() {
        let shop = one_done();
        for round in 1..=3 {
            assert_eq!(shop.next(), "converge");
            let id = format!("T00{}", round + 1);
            shop.append(TASKS, &format!("- [ ] {id} Gap {round} in src/b.rs\n"));
            // not recorded yet
            assert!(shop.stopped().contains("specknit auto converge"));
            let report = shop.control(&["converge"]).assert_code(0).json();
            assert_eq!(report["added"], json!([id]));
            shop.control(&["converge"]).assert_code(2);
            shop.accept(&id, "src/b.rs");
        }
        assert!(
            shop.stopped()
                .contains("all 3 rounds of convergence are used up")
        );
        shop.control(&["finish", "--tests", "ok"]).assert_code(2);
    }

    #[test]
    fn duplicates_and_changes_of_other_tasks_are_refused() {
        let shop = one_done();
        let before = shop.project.read(TASKS);
        shop.append(
            TASKS,
            "- [ ] T002 [P] Open in `src/a.rs` (depends on T001) (req:shop/fr-001#1)\n",
        );
        let refused = shop.control(&["converge"]).assert_code(1).json();
        let problems = refused["problems"].to_string();
        assert!(
            problems.contains("T002 says the same as T001"),
            "{problems}"
        );
        shop.project
            .write(TASKS, before.replace("Open in", "Do not open in"));
        shop.control(&["converge"]).assert_code(1);
        assert_eq!(shop.status()["rounds"], json!([]));
    }

    #[test]
    fn a_question_stops_the_run_until_it_is_resumed() {
        let mut shop = one_done();
        shop.control(&["converge", "--question", "On Sundays?"])
            .assert_code(0);
        assert!(shop.stopped().contains("On Sundays?"));
        shop.resume(&[]);
        assert_eq!(shop.next(), "converge");
    }
}

// [test:auto/fr-011#1]
mod end {
    use super::*;

    #[track_caller]
    fn finish(shop: &Shop, code: i32) -> Value {
        let args = ["finish", "--tests", "cargo test: 1 passed"];
        shop.control(&args).assert_code(code).json()
    }

    #[test]
    fn a_change_after_the_end_needs_another_check() {
        let shop = one_done();
        shop.control(&["finish", "--tests", "ok"]).assert_code(2);
        shop.control(&["converge"]).assert_code(0);
        let report = finish(&shop, 0);
        let checks = field(&report["checks"], "name");
        let expected = [
            "lint",
            "trace of the feature",
            "trace of the project",
            "verify",
        ];
        assert_eq!(checks, expected);
        assert_eq!(shop.next(), "complete");
        shop.project.write("README.md", "more\n");
        assert_eq!(shop.next(), "finish");
        finish(&shop, 0);
        // a complete run gives way to a new one
        shop.run(&["start"]).assert_code(0);
    }

    #[test]
    fn gaps_of_the_feature_and_new_defects_elsewhere_prevent_it() {
        let shop = unstarted(ONE);
        shop.project.write("src/old.rs", tag("impl:other/fr-001#1"));
        shop.run(&["start"]).assert_code(0);
        shop.begin(&["T001"]);
        shop.project.write("src/a.rs", tag("impl:shop/fr-001#1"));
        shop.pass("T001").assert_code(0);
        shop.control(&["converge"]).assert_code(0);
        let report = finish(&shop, 1);
        assert_eq!(report["checks"][1]["ok"], false);

        shop.control(&["reopen", "T001", "--reason", "no test"])
            .assert_code(0);
        shop.begin(&["T001"]);
        shop.append("src/a.rs", &tag("test:shop/fr-001#1"));
        shop.pass("T001").assert_code(0);
        shop.control(&["converge"]).assert_code(0);
        // the old defect moves, and a new one comes
        shop.project
            .write("src/old.rs", format!("\n{}", tag("impl:other/fr-001#1")));
        shop.project.write("src/new.rs", tag("impl:other/fr-002#1"));
        let report = finish(&shop, 1);
        assert_eq!(report["known_defects"].as_array().unwrap().len(), 1);
        let detail = report["checks"][2]["detail"].as_str().unwrap();
        assert!(
            detail.contains("fr-002") && !detail.contains("fr-001"),
            "{detail}"
        );
        std::fs::remove_file(shop.project.path().join("src/new.rs")).unwrap();
        finish(&shop, 0);
    }

    #[test]
    fn scenarios_and_test_reports_count_where_they_exist() {
        let shop = one_done();
        shop.control(&["converge"]).assert_code(0);
        shop.project
            .write("Cargo.toml", "[package]\nname = \"shop\"\n");
        let template = include_str!("../assets/templates/scenarios-template.md");
        let table = template
            .lines()
            .filter(|line| line.starts_with('|'))
            .take(2);
        let table = table.collect::<Vec<_>>().join("\n");
        let columns = table.lines().next().unwrap().matches('|').count() - 1;
        let row = format!("| Open |{}", " |".repeat(columns - 1));
        shop.project.write(
            "specs/001-shop/scenarios.md",
            format!("# S\n\n{table}\n{row}\n"),
        );
        for _ in 0..3 {
            let report = finish(&shop, 1);
            let failed = report["checks"].as_array().unwrap().iter();
            let failed = failed.filter(|check| check["ok"] == false);
            let names: Vec<_> = failed
                .map(|check| check["name"].as_str().unwrap())
                .collect();
            assert_eq!(names, ["verify", "scenarios"], "{report}");
        }
        // this does not go on forever either
        assert!(shop.stopped().contains("the final check failed 3 times"));
    }
}

// [test:auto/fr-012#1]
#[test]
fn the_report_explains_what_happened() {
    let shop = with_contract();
    shop.begin(&["T002", "T003"]);
    shop.project.write("src/server.rs", "2\n");
    shop.fail("T002");
    let status = shop.project.run(&["auto", "status", "--feature", "shop"]);
    let text = status.assert_code(0).stdout();
    for expected in [
        "Next step   start tasks",
        "T002  [P] Serve it in src/server.rs",
        "T003  attempt 1 since",
        "T004  needs T002 (prerequisite), T003 (prerequisite)",
        "Accepted\n  T001",
        "checks: cargo test: ok",
        "independent review: no findings",
        "T002 #1  failed: no error path",
        "evidence: server.rs:1",
    ] {
        assert!(text.contains(expected), "{expected}\n{text}");
    }
    let json = shop.status();
    assert_eq!(json["attempts"].as_array().unwrap().len(), 3);
    assert_eq!(json["attempts"][1]["end"]["evidence"], "server.rs:1");
}

// [test:project-plan/fr-008#1]
#[test]
fn a_task_of_another_feature_is_named_when_the_run_has_to_wait_for_it() {
    let login = "specs/002-login/tasks.md";
    let shop = unstarted(&LIST.replace("(depends on T002, T003)", "(depends on login/T001)"));
    shop.project.write("specs/002-login/spec.md", "# Login\n");
    let tasks = "# Tasks\n\n- [ ] T001 Write src/login.rs\n";
    shop.project.write(login, tasks);
    commit(&shop.project);
    shop.run(&["start"]).assert_code(0);
    for (task, file) in [
        ("T001", "docs/shop.txt"),
        ("T002", "src/server.rs"),
        ("T003", "src/client.rs"),
    ] {
        shop.accept(task, file);
    }
    let expected =
        "T004 needs login/T001 (prerequisite), and this run does not work on other features";
    assert_eq!(shop.stopped(), json!([expected]).to_string());
    shop.project.write(login, tasks.replace("[ ]", "[x]"));
    assert_eq!(shop.next(), "start T004");
}
