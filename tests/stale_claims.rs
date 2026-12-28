//! `specknit claim check`, `renew` and `widen`: what happens to a claim when the
//! main branch or the change goes another way.
#![cfg(unix)]

mod common;

use common::team::{LEDGER, Team, results};
use serde_json::{Value, json};

const SPEC: &str = "specs/001-login/spec.md";
const TASKS: &str = "specs/001-login/tasks.md";

fn change(team: &Team, file: &str, from: &str, to: &str) {
    let file = format!("seed/{file}");
    let text = team.dir.read(&file);
    assert!(text.contains(from), "{file} has no {from}");
    team.dir.write(&file, text.replace(from, to));
}

/// The claim of a task in `claim list`.
fn listed(team: &Team, task: &str) -> Value {
    let list = team.list("alice");
    let mut claims = list["claims"].as_array().unwrap().iter();
    let claim = claims.find(|claim| claim["task"] == task);
    claim.unwrap_or_else(|| panic!("{list:#}")).clone()
}

fn check(team: &Team, clone: &str, args: &[&str], code: i32) -> Value {
    let result = team.claim(clone, &[&["check", "--json"], args].concat());
    result.assert_code(code);
    let report = result.json();
    assert_eq!(report["ok"], code == 0, "{report:#}");
    report
}

fn problems(report: &Value) -> Vec<&str> {
    let problems = report["problems"].as_array().unwrap().iter();
    problems.map(|p| p["problem"].as_str().unwrap()).collect()
}

/// Alice has a claim whose task names a requirement that needs another one, with a
/// bound file, and one that has nothing to do with that.
fn team() -> (Team, [String; 2]) {
    let team = Team::new();
    let bindings = "[[bindings]]\nrequirements = [\"FR-001\"]\ninputs = [\"api/**\"]\n";
    team.dir
        .write("seed/specs/001-login/bindings.toml", bindings);
    team.dir.write("seed/api/login.json", "{}");
    let tasks = "specs/002-billing/tasks.md";
    change(&team, tasks, "invoice.rs", "invoice.rs (FR-001)");
    team.commit("Bind the interface");
    team.join("alice");
    let claims = ["billing/T001", "login/T002"].map(|task| team.taken("alice", task));
    (team, claims)
}

// [test:stale-claims/fr-001#1]
mod a_claim {
    use super::*;

    #[test]
    fn is_stale_after_a_change_of_what_it_relies_on() {
        let (team, [claim, other]) = team();
        assert_eq!(listed(&team, "billing/T001")["freshness"], "current");
        change(&team, SPEC, "fr-001#1", "fr-001#2");
        team.commit("Raise a revision");
        let stale = listed(&team, "billing/T001");
        assert_eq!(stale["freshness"], "stale");
        let inputs = stale["changed_inputs"].as_array().unwrap();
        assert_eq!(inputs.len(), 1, "{stale:#}");
        assert_eq!(inputs[0]["input"], "requirement");
        assert_eq!(inputs[0]["id"], "req:login/fr-001");
        // The other task names no requirement.
        assert_eq!(listed(&team, "login/T002")["freshness"], "current");
        check(&team, "alice", &[&claim], 1);
        check(&team, "alice", &[&other], 0);
    }

    #[test]
    fn is_stale_after_a_change_of_its_task() {
        let (team, _) = team();
        change(&team, TASKS, "in src/session.rs", "in src/store.rs");
        team.commit("Move the session");
        let stale = listed(&team, "login/T002");
        let inputs = stale["changed_inputs"].as_array().unwrap();
        let kinds: Vec<_> = inputs
            .iter()
            .map(|i| i["input"].as_str().unwrap())
            .collect();
        assert_eq!(kinds, ["task", "paths"]);
        assert_eq!(inputs[1]["added"], json!(["src/store.rs"]));
        assert_eq!(inputs[1]["removed"], json!(["src/session.rs"]));

        change(
            &team,
            TASKS,
            "src/store.rs",
            "src/store.rs (depends on T001)",
        );
        team.commit("Add a prerequisite");
        let stale = listed(&team, "login/T002");
        let last = stale["changed_inputs"].as_array().unwrap().last().unwrap();
        assert_eq!(last["input"], "prerequisites");
        assert_eq!(last["added"], json!(["login/T001"]));

        let tasks = team.dir.read(format!("seed/{TASKS}"));
        let tasks = tasks.lines().filter(|line| !line.contains("T002"));
        let tasks: Vec<&str> = tasks.collect();
        team.dir.write(format!("seed/{TASKS}"), tasks.join("\n"));
        team.commit("Drop the task");
        let stale = listed(&team, "login/T002");
        assert_eq!(stale["changed_inputs"][0]["input"], "gone");
    }

    #[test]
    fn stays_current_after_any_other_change() {
        let (team, claims) = team();
        // Another task and its box, code, another file, and a line break.
        change(&team, TASKS, "[ ] T001 [P] Check", "[x] T001 [P] Check");
        change(&team, "specs/002-billing/tasks.md", "Clean up", "Tidy up");
        change(&team, SPEC, "MUST do it", "MUST\ndo it");
        team.dir.write("seed/src/login.rs", "fn other() {}\n");
        team.dir.write("seed/README.md", "New\n");
        team.dir.write(
            "seed/specs/003-new/spec.md",
            "# New\n\n### FR-001: New\n\n`req:new/fr-001#1`\n\nIt MUST be.\n\nNeeds: impl, req:login/fr-001#1\n",
        );
        team.commit("Change other things");
        for task in ["billing/T001", "login/T002"] {
            assert_eq!(listed(&team, task)["freshness"], "current", "{task}");
        }
        check(&team, "alice", &claims.each_ref().map(String::as_str), 0);
    }

    #[test]
    fn of_a_broken_plan_cannot_be_compared() {
        let (team, [_, claim]) = team();
        change(&team, TASKS, "T003", "T001");
        team.commit("Use an ID twice");
        let unknown = listed(&team, "login/T002");
        assert_eq!(unknown["freshness"], "unknown");
        assert!(unknown["reason"].as_str().unwrap().contains("broken"));
        let report = check(&team, "alice", &[&claim], 1);
        assert_eq!(problems(&report), ["unknown"]);
    }

    #[test]
    fn of_a_finished_task_is_done_even_if_the_plan_is_broken() {
        let (team, _) = team();
        change(&team, TASKS, "[ ] T002", "[x] T002");
        change(&team, TASKS, "depends on T001", "depends on T009");
        team.commit("Finish T002, and wait for a task that does not exist");
        let done = listed(&team, "login/T002");
        assert_eq!(done["done"], true);
        assert_eq!(done["freshness"], "done");
    }
}

// [test:stale-claims/fr-002#1]
mod the_way {
    use super::*;

    fn ways(claim: &Value) -> Vec<Value> {
        let inputs = claim["changed_inputs"].as_array().unwrap().iter();
        inputs.map(|input| input["way"].clone()).collect()
    }

    #[test]
    fn leads_from_the_task_to_the_input() {
        let (team, _) = team();
        change(&team, SPEC, "MUST do", "MUST never do");
        team.dir.write("seed/api/login.json", "[]");
        team.commit("Change the interface");
        let to = |last: &[&str]| {
            let first = ["billing/T001", "req:billing/fr-001#1", "req:login/fr-001#1"];
            json!([&first[..], last].concat())
        };
        let stale = listed(&team, "billing/T001");
        assert_eq!(ways(&stale), [to(&[]), to(&["api/login.json"])]);
        let text = team.claim("alice", &["list"]);
        for part in [
            "billing/T001  stale, alice",
            "req:login/fr-001 has another text at #1",
            "billing/T001 → req:billing/fr-001#1 → req:login/fr-001#1 → api/login.json",
        ] {
            assert!(text.stdout().contains(part), "{text}");
        }
    }

    #[test]
    fn to_what_is_gone_is_the_old_one() {
        let (team, _) = team();
        let spec = "specs/002-billing/spec.md";
        change(&team, spec, ", req:login/fr-001#*", "");
        team.commit("Need nothing else");
        let stale = listed(&team, "billing/T001");
        let input = &stale["changed_inputs"][0];
        assert_eq!(input["id"], "req:login/fr-001");
        assert_eq!(input["after"], Value::Null);
        let old = json!(["billing/T001", "req:billing/fr-001#1", "req:login/fr-001#1"]);
        assert_eq!(input["way"], old);
    }
}

// [test:stale-claims/fr-003#1]
mod the_plan {
    use super::*;

    fn ready(team: &Team, clone: &str) -> Value {
        let result = team
            .dir
            .run_in(clone, &["tasks", "ready", "--all", "--json"]);
        result.assert_code(0);
        result.json()
    }

    fn ids(tasks: &Value) -> Vec<&str> {
        let tasks = tasks.as_array().unwrap().iter();
        tasks.map(|task| task["id"].as_str().unwrap()).collect()
    }

    #[test]
    fn leaves_out_what_is_claimed_and_says_what_is_stale() {
        let (team, _) = team();
        change(&team, SPEC, "fr-001#1", "fr-001#2");
        team.commit("Raise a revision");
        team.claim("alice", &["list"]).assert_code(0);
        // It asks nobody.
        team.git("alice", &["remote", "set-url", "origin", "../nowhere.git"]);
        let answer = ready(&team, "alice");
        assert_eq!(ids(&answer["ready"]), ["login/T001"]);
        let claims = answer["last_seen"]["claims"].as_array().unwrap();
        assert_eq!(claims.len(), 2);
        let args = ["tasks", "ready", "--all"];
        let text = team.dir.run_in("alice", &args);
        for part in [
            "as of the last `specknit claim`",
            "billing/T001  stale, alice",
            "req:login/fr-001 is at #2, and was at #1",
        ] {
            assert!(text.stdout().contains(part), "{text}");
        }
    }

    #[test]
    fn counts_the_files_that_a_claim_has() {
        let (team, [_, claim]) = team();
        let billing = "specs/002-billing/tasks.md";
        let before = ready(&team, "alice");
        assert_eq!(ids(&before["ready"]), ["login/T001"]);
        // Another task gets the file that the claim was widened to.
        let args = [
            "widen",
            &claim,
            "--path",
            "src/login.rs",
            "--reason",
            "Both",
        ];
        team.claim("alice", &args).assert_code(0);
        let after = ready(&team, "alice");
        assert!(ids(&after["ready"]).is_empty(), "{after:#}");
        let conflict = &after["waiting"][0]["conflicts"][0];
        assert_eq!(after["waiting"][0]["id"], "login/T001");
        assert_eq!(conflict["with"]["id"], "login/T002");
        assert_eq!(conflict["path"], "src/login.rs");

        // A stale claim keeps its files, whatever the task says now.
        change(&team, billing, "src/billing/invoice.rs", "src/bill.rs");
        change(
            &team,
            billing,
            "Clean up src/billing/",
            "Clean up src/bills/",
        );
        change(
            &team,
            billing,
            "again in src/login.rs",
            "in src/billing/invoice.rs",
        );
        team.commit("Move the invoice");
        team.git("alice", &["pull", "-q", "origin", "main"]);
        team.claim("alice", &["list"]).assert_code(0);
        let moved = ready(&team, "alice");
        let waiting = moved["waiting"].as_array().unwrap().iter();
        let mut asks = waiting.filter(|task| task["id"] == "billing/T002");
        let conflict = &asks.next().unwrap_or_else(|| panic!("{moved:#}"))["conflicts"][0];
        assert_eq!(conflict["with"]["id"], "billing/T001");
    }

    #[test]
    fn is_the_same_as_before_without_claims() {
        let team = Team::new();
        team.join("alice");
        let args = ["tasks", "ready", "--all", "--json"];
        let before = team.dir.run_in("alice", &args);
        before.assert_code(0);
        team.claim("alice", &["list"]).assert_code(0);
        let after = team.dir.run_in("alice", &args);
        assert_eq!(before.stdout(), after.stdout());
        assert!(before.json().get("last_seen").is_none());
        // And without a repository.
        std::fs::remove_dir_all(team.path().join("alice/.git")).unwrap();
        assert_eq!(team.dir.run_in("alice", &args).stdout(), after.stdout());
    }
}

// [test:stale-claims/fr-004#1]
mod a_renewal {
    use super::*;

    #[test]
    fn accepts_the_new_inputs_and_keeps_the_claim() {
        let (team, [claim, _]) = team();
        change(&team, SPEC, "fr-001#1", "fr-001#2");
        team.commit("Raise a revision");
        let report = check(&team, "alice", &[&claim], 1);
        assert_eq!(problems(&report), ["stale"]);
        let result = team.claim("alice", &["renew", &claim, "--json"]);
        result.assert_code(0);
        let answer = &result.json()["answers"][0];
        assert_eq!(answer["result"], "renewed");
        assert_eq!(answer["accepted"][0]["id"], "req:login/fr-001");
        check(&team, "alice", &[&claim], 0);
        let renewed = listed(&team, "billing/T001");
        assert_eq!(renewed["id"], *claim);
        assert_eq!(renewed["generation"], 1);
        assert_eq!(renewed["freshness"], "current");
        assert_ne!(renewed["renewed"], Value::Null);
        // There is nothing to write for a claim that is current.
        let entries = team.entries();
        team.claim("alice", &["renew", &claim]).assert_code(0);
        assert_eq!(team.entries(), entries);
    }

    #[test]
    fn is_refused_for_the_claim_of_somebody_else_or_an_old_one() {
        let (team, [claim, _]) = team();
        team.join("bob");
        let renew = |clone: &str| {
            let result = team.claim(clone, &["renew", &claim, "--json"]);
            result.assert_code(1);
            results(&result.json())
        };
        assert_eq!(renew("bob"), ["other-owner"]);
        let args = ["takeover", "billing/T001", "--reason", "Alice is ill"];
        team.claim("bob", &args).assert_code(0);
        assert_eq!(renew("alice"), ["ended"]);
    }

    #[test]
    fn is_refused_if_the_new_files_belong_to_somebody() {
        let (team, [_, claim]) = team();
        team.join("bob");
        team.taken("bob", "login/T001");
        change(&team, TASKS, "in src/session.rs", "in src/login.rs");
        team.commit("Move the session");
        let result = team.claim("alice", &["renew", &claim, "--json"]);
        result.assert_code(1);
        assert_eq!(results(&result.json()), ["overlap"]);
        assert_eq!(listed(&team, "login/T002")["freshness"], "stale");
    }

    #[test]
    fn has_one_answer_for_one_request() {
        let (team, [claim, _]) = team();
        change(&team, SPEC, "fr-001#1", "fr-001#2");
        team.commit("Raise a revision");
        let args = ["renew", &claim, "--request", "again", "--json"];
        let first = team.claim("alice", &args);
        let entries = team.entries();
        let second = team.claim("alice", &args);
        second.assert_code(0);
        assert_eq!(team.entries(), entries);
        assert_eq!(results(&first.json()), results(&second.json()));
        // What the first answer said is not made up.
        assert!(second.json()["answers"][0].get("accepted").is_none());
    }
}

// [test:stale-claims/fr-005#1]
#[test]
fn a_changed_setting_is_shown_and_makes_no_claim_stale() {
    let (team, [claim, _]) = team();
    team.dir
        .write("seed/specknit.toml", "[policy]\nlevel = \"strict\"\n");
    team.commit("Demand more");
    let report = check(&team, "alice", &[&claim], 0);
    let checked = &report["claims"][0];
    assert_eq!(checked["freshness"], "current");
    let changes = checked["changed_settings"].as_array().unwrap();
    assert!(!changes.is_empty(), "{checked:#}");
    let shown = listed(&team, "billing/T001");
    assert_eq!(shown["changed_settings"], checked["changed_settings"]);
    for args in [&["list"][..], &["check", &claim]] {
        let text = team.claim("alice", args);
        assert!(
            text.stdout().contains("which makes no claim stale: policy"),
            "{text}"
        );
    }
}

// [test:stale-claims/fr-006#1]
mod a_change {
    use super::*;

    #[test]
    fn stays_in_the_claimed_paths() {
        let (team, [invoice, session]) = team();
        team.join("bob");
        team.taken("bob", "login/T001");
        let write = |file: &str| team.dir.write(format!("alice/{file}"), "// new\n");
        write("src/billing/invoice.rs");
        let report = check(&team, "alice", &[&invoice], 0);
        assert_eq!(report["changed_files"], json!(["src/billing/invoice.rs"]));
        // Committed and not committed, new and deleted, all count.
        write("src/session.rs");
        team.git("alice", &["add", "-A"]);
        team.git("alice", &["commit", "-qm", "Work"]);
        write("src/login.rs");
        std::fs::remove_file(team.path().join("alice/api/login.json")).unwrap();
        let report = check(&team, "alice", &[&invoice], 1);
        let expected = json!([
            {"problem": "out-of-scope", "file": "api/login.json"},
            {"problem": "out-of-scope", "file": "src/login.rs", "held_by": ["login/T001", "bob"]},
            {"problem": "out-of-scope", "file": "src/session.rs", "held_by": ["login/T002", "alice"]},
        ]);
        assert_eq!(report["problems"], expected);
        let report = check(&team, "alice", &[&invoice, &session], 1);
        assert_eq!(problems(&report).len(), 2);
        // Without an ID, the claims that the change is about count.
        let report = check(&team, "alice", &[], 1);
        assert_eq!(report["claims"].as_array().unwrap().len(), 2);
        assert_eq!(problems(&report).len(), 2);
    }

    #[test]
    fn needs_a_claim_that_is_still_there() {
        let (team, [claim, _]) = team();
        team.join("bob");
        team.dir.write("bob/src/session.rs", "// mine\n");
        let report = check(&team, "bob", &[], 1);
        assert_eq!(problems(&report), ["no-claim", "out-of-scope"]);
        let why = |clone: &str, claim: &str| {
            let report = check(&team, clone, &[claim], 1);
            report["problems"][0]["why"].as_str().unwrap().to_string()
        };
        assert_eq!(why("bob", &claim), "other-owner");
        assert_eq!(why("alice", "nothing"), "unknown-claim");
        // Another agent of the same person has it now.
        let args = ["takeover", "billing/T001", "--reason", "It hangs"];
        team.claim("alice", &args).assert_code(0);
        assert_eq!(why("alice", &claim), "ended");
    }

    #[test]
    fn checks_only_the_boxes_of_its_tasks() {
        let (team, [_, claim]) = team();
        let tasks = team.dir.read(format!("alice/{TASKS}"));
        let write = |text: &str| team.dir.write(format!("alice/{TASKS}"), text);
        let own = tasks.replace("[ ] T002", "[X] T002");
        write(&own);
        check(&team, "alice", &[&claim], 0);
        check(&team, "alice", &[], 0);
        for (text, line) in [
            (own.replace("[ ] T001", "[x] T001"), 5),
            (own.replace("Keep the session", "Forget the session"), 6),
            (format!("{own}- [ ] T004 [P] Write src/more.rs\n"), 8),
        ] {
            write(&text);
            let report = check(&team, "alice", &[&claim], 1);
            assert_eq!(problems(&report), ["tasks"]);
            assert_eq!(report["problems"][0]["line"], line, "{report:#}");
        }
        std::fs::remove_file(team.path().join(format!("alice/{TASKS}"))).unwrap();
        assert_eq!(problems(&check(&team, "alice", &[&claim], 1)), ["tasks"]);
    }

    #[test]
    fn cannot_bring_its_own_rules() {
        let (team, [claim, _]) = team();
        // The base is the branch of the remote, whatever the clone calls so.
        team.dir.write("alice/src/login.rs", "// new\n");
        team.git("alice", &["commit", "-qam", "Out of scope"]);
        team.git("alice", &["update-ref", "refs/remotes/origin/main", "HEAD"]);
        for base in ["main", "origin/main"] {
            let report = check(&team, "alice", &[&claim, "--base", base], 1);
            assert_eq!(problems(&report), ["out-of-scope"]);
        }
        team.claim("alice", &["check", "--base", "HEAD~1"])
            .assert_code(2);
    }

    #[test]
    fn of_a_task_without_files_may_be_anywhere_but_in_the_rules() {
        let team = Team::new();
        team.join("alice");
        let claim = team.taken("alice", "billing/T003");
        team.dir.write("alice/src/money.rs", "// new\n");
        check(&team, "alice", &[&claim], 0);
        team.dir.write("alice/specknit.toml", "[policy]\n");
        team.dir.write(format!("alice/{SPEC}"), "# Nothing\n");
        let report = check(&team, "alice", &[&claim], 1);
        assert_eq!(problems(&report), ["out-of-scope"; 2]);
    }

    #[test]
    fn in_a_project_below_the_root_counts_everywhere() {
        let team = Team::new();
        for file in ["spec.md", "tasks.md"] {
            let text = team.dir.read(format!("seed/specs/001-login/{file}"));
            team.dir
                .write(format!("seed/apps/web/specs/001-login/{file}"), text);
        }
        team.dir
            .write("seed/apps/web/.specify/memory/constitution.md", "# Rules\n");
        team.commit("Add a second project");
        team.join("alice");
        let root = team.taken("alice", "login/T002");
        let claim = team.taken("alice/apps/web", "login/T002");
        team.dir.write("alice/apps/web/src/session.rs", "// new\n");
        check(&team, "alice/apps/web", &[&claim], 0);
        team.dir.write("alice/src/session.rs", "// new\n");
        let report = check(&team, "alice/apps/web", &[&claim], 1);
        assert_eq!(report["problems"][0]["file"], "src/session.rs");
        // A claim of the other project cannot be judged from here.
        let report = check(&team, "alice/apps/web", &[&claim, &root], 1);
        assert_eq!(problems(&report), ["unknown"]);
        let result = team.claim("alice/apps/web", &["renew", &root, "--json"]);
        assert_eq!(results(&result.json()), ["other-project"]);
    }

    #[test]
    fn of_a_finished_task_has_no_claim() {
        let (team, [_, claim]) = team();
        change(&team, TASKS, "[ ] T002", "[x] T002");
        team.commit("Finish T002");
        team.dir.write("alice/src/session.rs", "// more\n");
        let report = check(&team, "alice", &[&claim], 1);
        assert_eq!(problems(&report), ["done", "out-of-scope"]);
    }

    #[test]
    fn is_not_checked_without_an_answer() {
        let (team, [claim, _]) = team();
        team.git("alice", &["remote", "set-url", "origin", "../nowhere.git"]);
        let result = team.claim("alice", &["check", &claim]);
        result.assert_code(2);
        assert_eq!(result.stdout(), "");
    }
}

// [test:stale-claims/fr-007#1]
mod commits {
    use super::*;

    fn commit(team: &Team, clone: &str, file: &str) {
        team.dir.write(format!("{clone}/{file}"), "// new\n");
        team.git(clone, &["add", "-A"]);
        team.git(clone, &["commit", "-qm", "Work"]);
    }

    #[test]
    fn belong_to_their_authors() {
        let (team, [_, claim]) = team();
        commit(&team, "alice", "src/session.rs");
        team.git("alice", &["push", "-q", "origin", "HEAD:refs/heads/work"]);
        // A machine with its own name, and with files that the tests wrote.
        team.join("ci");
        team.git("ci", &["checkout", "-q", "work"]);
        team.dir.write("ci/report.xml", "<results/>");
        check(&team, "ci", &[], 1);
        for args in [&["--commits"][..], &["--commits", &claim]] {
            let report = check(&team, "ci", args, 0);
            let owner = json!([{"name": "alice", "confirmed": false}]);
            assert_eq!(report["owners"], owner);
            assert_eq!(report["claims"][0]["id"], *claim);
        }
        std::fs::remove_file(team.path().join("ci/report.xml")).unwrap();
        commit(&team, "ci", "src/other.rs");
        let report = check(&team, "ci", &["--commits"], 1);
        assert_eq!(problems(&report), ["out-of-scope"]);
    }

    #[test]
    fn need_the_signature_of_a_member_if_claims_do() {
        let team = Team::new();
        team.join("alice");
        let key = team.key("alice");
        team.dir.write(
            "seed/specknit.toml",
            format!("[coordination]\nrequire_signatures = true\n[coordination.members]\nalice = [\"{key}\"]\n"),
        );
        team.commit("Demand signatures");
        team.git("alice", &["pull", "-q"]);
        team.taken("alice", "login/T002");
        team.git("alice", &["config", "commit.gpgsign", "true"]);
        commit(&team, "alice", "src/session.rs");
        let report = check(&team, "alice", &["--commits"], 0);
        let owner = json!([{"name": "alice", "confirmed": true}]);
        assert_eq!(report["owners"], owner);
        // Somebody writes the name of Alice into a commit.
        team.git("alice", &["config", "commit.gpgsign", "false"]);
        commit(&team, "alice", "src/session.rs2");
        let report = check(&team, "alice", &["--commits"], 1);
        assert_eq!(problems(&report), ["commit", "out-of-scope"]);
        assert_eq!(report["problems"][0]["reason"], "it is not signed");
    }
}

// [test:stale-claims/fr-008#1]
mod a_file_that_the_task_needs {
    use super::*;

    fn widen(team: &Team, claim: &str, path: &str, code: i32) -> Value {
        let reason = ["--reason", "The list of modules"];
        let args = [&["widen", claim, "--path", path, "--json"], &reason[..]].concat();
        let result = team.claim("alice", &args);
        result.assert_code(code);
        if code == 2 {
            Value::Null
        } else {
            result.json()
        }
    }

    #[test]
    fn is_added_to_the_claim() {
        let (team, [_, claim]) = team();
        team.join("bob");
        team.dir.write("alice/src/lib.rs", "mod session;\n");
        check(&team, "alice", &[&claim], 1);
        let answer = widen(&team, &claim, "src/lib.rs", 0);
        assert_eq!(answer["answers"][0]["added"], json!(["src/lib.rs"]));
        check(&team, "alice", &[&claim], 0);
        let shown = listed(&team, "login/T002");
        assert_eq!(shown["paths"], json!(["src/session.rs", "src/lib.rs"]));
        assert_eq!(shown["added"]["src/lib.rs"], "The list of modules");
        // It is no change of an input, and it keeps others away.
        assert_eq!(shown["freshness"], "current");
        change(
            &team,
            "specs/002-billing/tasks.md",
            "Clean up src/billing/",
            "Clean up src/lib.rs",
        );
        team.commit("Move the work");
        assert_eq!(
            results(&team.take("bob", &["billing/T004"]).json()),
            ["overlap"]
        );
        // The same once more writes nothing.
        let entries = team.entries();
        widen(&team, &claim, "src/lib.rs", 0);
        assert_eq!(team.entries(), entries);

        // A renewal keeps it.
        change(&team, TASKS, "Keep the session", "Keep each session");
        team.commit("Change the task");
        team.claim("alice", &["renew", &claim]).assert_code(0);
        let shown = listed(&team, "login/T002");
        assert_eq!(shown["paths"], json!(["src/session.rs", "src/lib.rs"]));
        assert_eq!(shown["freshness"], "current");
    }

    #[test]
    fn is_refused_if_somebody_has_it_or_it_is_a_rule() {
        let (team, [_, claim]) = team();
        team.join("bob");
        team.taken("bob", "login/T001");
        let answer = widen(&team, &claim, "src/login.rs", 1);
        assert_eq!(results(&answer), ["overlap"]);
        let entries = team.entries();
        for path in [
            SPEC,
            "specknit.toml",
            ".specify/memory/constitution.md",
            "../x",
            "/etc",
            "src/*",
            "",
        ] {
            widen(&team, &claim, path, 2);
        }
        assert_eq!(team.entries(), entries);
    }

    #[test]
    fn is_not_the_directory_of_the_project() {
        let team = Team::new();
        for file in [SPEC, TASKS] {
            let text = team.dir.read(format!("seed/{file}"));
            team.dir.write(format!("seed/apps/web/{file}"), text);
        }
        team.dir
            .write("seed/apps/web/.specify/memory/constitution.md", "# Rules\n");
        team.dir.write("seed/apps/web/specknit.toml", "");
        team.commit("Add a second project");
        team.join("alice");
        let result = team.take("alice/apps/web", &["login/T002"]);
        result.assert_code(0);
        let claim = result.json()["answers"][0]["claim"]["id"].clone();
        let claim = claim.as_str().unwrap();
        let entries = team.entries();
        let widen = |path: &str| {
            let args = ["widen", claim, "--path", path, "--reason", "All of it"];
            team.claim("alice/apps/web", &args)
        };
        for path in ["apps", "apps/web", "apps/web/", "Apps/Web/specknit.toml"] {
            widen(path).assert_code(2);
        }
        assert_eq!(team.entries(), entries);
        widen("apps/web/src").assert_code(0);
        widen("apps/other").assert_code(0);
    }

    #[test]
    fn is_no_question_for_a_task_that_runs_alone() {
        let team = Team::new();
        team.join("alice");
        let claim = team.taken("alice", "billing/T003");
        let answer = widen(&team, &claim, "src/lib.rs", 1);
        assert_eq!(results(&answer), ["everything"]);
    }
}

#[test]
fn the_entries_say_what_was_accepted() {
    let (team, [claim, _]) = team();
    change(&team, SPEC, "fr-001#1", "fr-001#2");
    team.commit("Raise a revision");
    team.claim("alice", &["renew", &claim]).assert_code(0);
    let show = format!("{LEDGER}:entry.json");
    let entry: Value = serde_json::from_str(&team.git("remote.git", &["show", &show])).unwrap();
    assert_eq!(entry["kind"], "renew");
    assert_eq!(entry["claims"][0]["id"], *claim);
    let now = entry["claims"][0]["inputs"]["requirements"]["req:login/fr-001"].as_str();
    assert!(now.unwrap().starts_with("2 "), "{entry:#}");
    // Nobody can renew a claim by writing an entry in their own name.
    let forged = entry.to_string().replace("alice", "bob");
    let request = entry["request"].as_str().unwrap();
    team.forge("alice", &forged.replace(request, "forged"), false);
    let list = team.list("alice");
    assert_eq!(list["not_counted"].as_array().unwrap().len(), 1);
}
