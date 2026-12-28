//! `specknit claim` with several clones of one bare repository.
#![cfg(unix)]

mod common;

use std::collections::BTreeSet;
use std::path::Path;

use common::team::{LEDGER, Team, id, results};
use serde_json::{Value, json};

const CLONES: usize = 40;

/// Run something in many clones at the same moment.
fn at_once<T: Send>(count: usize, run: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let start = std::sync::Barrier::new(count);
    std::thread::scope(|scope| {
        let one = |number| {
            let (start, run) = (&start, &run);
            scope.spawn(move || {
                start.wait();
                run(number)
            })
        };
        let all: Vec<_> = (0..count).map(one).collect();
        all.into_iter()
            .map(|thread| thread.join().unwrap())
            .collect()
    })
}

fn active(list: &Value) -> Vec<&Value> {
    let claims = list["claims"].as_array().unwrap().iter();
    claims.filter(|claim| claim["state"] == "active").collect()
}

// [test:claims/fr-001#1]
mod the_ledger {
    use super::*;

    #[test]
    fn is_a_branch_with_one_commit_for_each_change() {
        let team = Team::new();
        team.join("alice");
        let status = team.git("alice", &["status", "--porcelain"]);
        let head = team.git("alice", &["rev-parse", "HEAD"]);
        let result = team.take("alice", &["login/T001", "login/T002"]);
        result.assert_code(0);
        team.claim("alice", &["release", &id(&result.json())])
            .assert_code(0);
        assert_eq!(team.entries(), 2);

        let titles = team.git("remote.git", &["log", "--reverse", "--format=%s", LEDGER]);
        let titles: Vec<_> = titles.lines().collect();
        assert_eq!(titles[0], "alice: take login/T001, login/T002");
        assert!(titles[1].starts_with("alice: release "), "{titles:?}");
        let first = format!("{LEDGER}~1:entry.json");
        let entry: Value =
            serde_json::from_str(&team.git("remote.git", &["show", &first])).unwrap();
        assert_eq!(entry["version"], 1);
        assert_eq!(entry["kind"], "take");
        assert_eq!(entry["claims"][0]["task"], "login/T001");
        assert_eq!(entry["claims"][0]["generation"], 1);
        assert_eq!(entry["claims"][0]["paths"], json!(["src/login.rs"]));
        // The clone looks as before.
        assert_eq!(team.git("alice", &["status", "--porcelain"]), status);
        assert_eq!(team.git("alice", &["rev-parse", "HEAD"]), head);
        assert_eq!(team.git("alice", &["branch", "--list"]), "* main");
    }

    #[test]
    fn of_a_newer_version_is_refused() {
        let team = Team::new();
        team.join("alice");
        for text in [
            r#"{"version": 2, "kind": "take"}"#,
            r#"{"version": 1, "kind": "finish"}"#,
        ] {
            team.forge("alice", text, false);
            let result = team.take("alice", &["login/T001"]);
            result.assert_code(2);
            assert!(result.stderr().contains("install a newer one"), "{result}");
        }
        assert_eq!(team.entries(), 2);
    }

    #[test]
    fn shows_what_breaks_its_rules_and_does_not_count_it() {
        let team = Team::new();
        team.join("alice");
        team.join("bob");
        team.taken("alice", "login/T001");
        let show = format!("{LEDGER}:entry.json");
        let entry = team.git("remote.git", &["show", &show]);
        // Somebody writes a second claim for the task, and something else.
        let second = entry
            .replace("alice", "bob")
            .replace("\"request\": \"", "\"request\": \"x");
        let request = |text: &str| {
            let entry: Value = serde_json::from_str(text).unwrap();
            entry["request"].as_str().unwrap().to_string()
        };
        let second = second.replace(&format!("{}-1", request(&entry)), "other-1");
        team.forge("bob", &second, false);
        team.forge("bob", "no JSON", false);

        let list = team.list("alice");
        assert_eq!(active(&list).len(), 1);
        assert_eq!(active(&list)[0]["owner"]["name"], "alice");
        let not_counted = list["not_counted"].as_array().unwrap();
        assert_eq!(not_counted.len(), 2, "{list:#}");
        let result = team.claim("alice", &["list"]);
        assert!(result.stdout().contains("Not counted"), "{result}");
        // A claim that does not count still uses up a number.
        let taken = team.claim(
            "bob",
            &[
                "takeover",
                "login/T001",
                "--reason",
                "Alice is ill",
                "--json",
            ],
        );
        taken.assert_code(0);
        assert_eq!(taken.json()["answers"][0]["claim"]["generation"], 3);
    }

    #[test]
    fn that_was_replaced_or_deleted_is_noticed() {
        let team = Team::new();
        team.join("alice");
        team.taken("alice", "login/T001");
        team.git("remote.git", &["update-ref", "-d", LEDGER]);
        let result = team.take("alice", &["login/T001"]);
        result.assert_code(2);
        assert!(result.stderr().contains("replaced or deleted"), "{result}");
        assert_eq!(team.entries(), 0);
        // The message names the way out.
        let command = result
            .stderr()
            .split('`')
            .find(|part| part.starts_with("git "));
        let args: Vec<&str> = command.unwrap().split(' ').skip(1).collect();
        team.git("alice", &args);
        team.taken("alice", "login/T001");
    }

    #[test]
    fn is_read_as_a_whole_or_not_at_all() {
        let team = Team::new();
        team.join("alice");
        team.taken("alice", "login/T001");
        team.taken("alice", "login/T002");
        let url = format!("file://{}/remote.git", team.path().display());
        let options = [
            "clone",
            "-q",
            "--depth=1",
            "--no-single-branch",
            &url,
            "carol",
        ];
        team.git("", &options);
        team.git("carol", &["config", "user.name", "carol"]);
        team.git("carol", &["config", "user.email", "carol@example.com"]);
        let result = team.take("carol", &["login/T001"]);
        result.assert_code(2);
        assert!(result.stderr().contains("shallow"), "{result}");
        // A shallow clone that does not know the ledger yet gets all of it.
        let options = ["clone", "-q", "--depth=1", &url, "dave"];
        team.git("", &options);
        assert_eq!(active(&team.list("dave")).len(), 2);
    }
}

// [test:claims/fr-002#1]
mod a_race {
    use super::*;

    #[test]
    fn has_one_winner() {
        let team = Team::new();
        for number in 0..CLONES {
            team.join(&format!("dev{number}"));
        }
        let results = at_once(CLONES, |number| {
            team.take(&format!("dev{number}"), &["login/T001"])
        });
        let won = results.iter().filter(|result| result.code() == 0);
        assert_eq!(won.count(), 1);
        for lost in results.iter().filter(|result| result.code() != 0) {
            lost.assert_code(1);
            assert_eq!(super::results(&lost.json()), ["already-claimed"], "{lost}");
        }
        assert_eq!(team.entries(), 1);
    }

    #[test]
    fn for_different_tasks_ends_with_all_of_them() {
        let team = Team::with_tasks(8, "");
        for number in 0..8 {
            team.join(&format!("dev{number}"));
        }
        let results = at_once(8, |number| {
            let task = format!("many/T{:03}", number + 1);
            team.take(&format!("dev{number}"), &[&task])
        });
        for result in results {
            result.assert_code(0);
        }
        let list = team.list("dev0");
        let ids: BTreeSet<_> = active(&list).iter().map(|c| c["id"].to_string()).collect();
        assert_eq!(ids.len(), 8);
        assert_eq!(team.entries(), 8);
    }

    #[test]
    fn is_not_confused_with_a_missing_right() {
        let team = Team::new();
        team.join("alice");
        team.hook(
            "pre-receive",
            "echo 'You are not allowed to push' >&2; exit 1",
        );
        let result = team.take("alice", &["login/T001"]);
        result.assert_code(2);
        let message = result.stderr();
        assert!(message.contains("nothing was changed"), "{result}");
        assert!(message.contains("You are not allowed to push"), "{result}");
        assert_eq!(team.entries(), 0);
    }
}

// [test:claims/fr-003#1]
mod a_task {
    use super::*;

    #[test]
    fn is_claimed_only_if_it_is_ready_on_the_main_branch() {
        let team = Team::new();
        team.join("alice");
        // What only the clone has does not matter.
        let tasks = team.dir.read("alice/specs/001-login/tasks.md");
        let done = tasks.replace("[ ] T001", "[x] T001");
        team.dir.write("alice/specs/001-login/tasks.md", &done);
        let result = team.take(
            "alice",
            &["login/T003", "billing/T005", "login/T009", "T001"],
        );
        result.assert_code(1);
        assert_eq!(results(&result.json()), ["not-ready"; 4]);
        let text = team.claim("alice", &["take", "billing/T005"]);
        assert!(text.stdout().contains("login/T001"), "{text}");
        assert_eq!(team.entries(), 0);

        team.dir.write("seed/specs/001-login/tasks.md", &done);
        team.commit("Finish T001");
        let result = team.take("alice", &["login/T003", "billing/T005", "login/T001"]);
        assert_eq!(results(&result.json()), ["claimed", "claimed", "not-ready"]);
    }

    #[test]
    fn is_refused_if_its_paths_are_taken() {
        let team = Team::new();
        team.join("alice");
        team.join("bob");
        team.taken("alice", "login/T001");
        team.taken("alice", "billing/T001");
        // The same file, and a directory with a file in it.
        let result = team.take("bob", &["billing/T002", "billing/T004"]);
        result.assert_code(1);
        let answer = result.json();
        assert_eq!(results(&answer), ["overlap", "overlap"]);
        assert_eq!(answer["answers"][0]["with"]["task"], "login/T001");
        assert_eq!(answer["answers"][0]["with"]["owner"]["name"], "alice");
        assert_eq!(answer["answers"][1]["path"], "src/billing/");
    }

    #[test]
    fn without_files_is_claimed_alone() {
        let team = Team::new();
        team.join("alice");
        team.join("bob");
        let claim = team.taken("alice", "billing/T003");
        let result = team.take("bob", &["login/T002"]);
        assert_eq!(results(&result.json()), ["alone"]);
        team.claim("alice", &["release", &claim]).assert_code(0);
        team.taken("bob", "login/T002");
        let result = team.take("alice", &["billing/T003"]);
        assert_eq!(results(&result.json()), ["alone"]);
    }

    #[test]
    fn that_is_done_on_the_main_branch_holds_nothing() {
        let team = Team::new();
        team.join("alice");
        team.join("bob");
        team.taken("alice", "login/T001");
        let tasks = team.dir.read("seed/specs/001-login/tasks.md");
        team.dir.write(
            "seed/specs/001-login/tasks.md",
            tasks.replace("[ ] T001", "[x] T001"),
        );
        team.commit("Finish T001");
        team.taken("bob", "billing/T002");
        assert_eq!(team.list("bob")["claims"][0]["done"], true);
    }

    #[test]
    fn that_is_done_holds_nothing_even_if_another_one_breaks_the_plan() {
        let team = Team::new();
        team.join("alice");
        team.join("bob");
        team.taken("alice", "login/T001");
        let tasks = team.dir.read("seed/specs/001-login/tasks.md");
        let tasks = tasks.replace("[ ] T001", "[x] T001");
        team.dir.write(
            "seed/specs/001-login/tasks.md",
            tasks.replace("depends on T001", "depends on T009"),
        );
        team.commit("Finish T001, and wait for a task that does not exist");
        assert_eq!(
            results(&team.take("bob", &["login/T002"]).json()),
            ["not-ready"]
        );
        team.taken("bob", "billing/T002");
        assert_eq!(team.list("bob")["claims"][0]["done"], true);
    }

    #[test]
    fn belongs_to_a_project_below_the_root() {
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
        let args = ["take", "login/T001", "--request", "first"];
        team.claim("alice", &args).assert_code(0);
        // The request was about the task of the other project.
        team.claim("alice/apps/web", &args).assert_code(2);
        let result = team.take("alice/apps/web", &["login/T001"]);
        result.assert_code(0);
        let paths = &result.json()["answers"][0]["claim"]["paths"];
        assert_eq!(*paths, json!(["apps/web/src/login.rs"]));
        assert_eq!(team.list("alice")["claims"][1]["project"], "apps/web");
    }
}

// [test:claims/fr-004#1]
mod several_tasks {
    use super::*;

    const FIVE: [&str; 5] = [
        "many/T001",
        "many/T002",
        "many/T003",
        "many/T004",
        "many/T005",
    ];

    #[test]
    fn are_claimed_as_far_as_possible_in_one_push() {
        let team = Team::with_tasks(5, "");
        team.join("alice");
        team.join("bob");
        team.taken("alice", FIVE[2]);
        let result = team.take("bob", &FIVE);
        result.assert_code(1);
        let expected = [
            "claimed",
            "claimed",
            "already-claimed",
            "claimed",
            "claimed",
        ];
        assert_eq!(results(&result.json()), expected);
        assert_eq!(active(&team.list("bob")).len(), 5);
        assert_eq!(team.entries(), 2);
    }

    #[test]
    fn are_claimed_together_or_not_at_all() {
        let team = Team::with_tasks(5, "");
        team.join("alice");
        team.join("bob");
        team.taken("alice", FIVE[2]);
        let args = [&["take", "--all-or-nothing", "--json"], &FIVE[..]].concat();
        let result = team.claim("bob", &args);
        result.assert_code(1);
        let expected = [
            "not-all",
            "not-all",
            "already-claimed",
            "not-all",
            "not-all",
        ];
        assert_eq!(results(&result.json()), expected);
        assert_eq!(team.entries(), 1);
    }

    #[test]
    fn stand_in_the_way_of_each_other() {
        let team = Team::new();
        team.join("alice");
        let result = team.take("alice", &["login/T001", "billing/T002", "billing/T003"]);
        assert_eq!(results(&result.json()), ["claimed", "overlap", "alone"]);
        team.take("alice", &["login/T002", "login/T002"])
            .assert_code(2);
    }
}

// [test:claims/fr-005#1]
#[test]
fn nobody_gets_more_claims_than_allowed() {
    let team = Team::with_tasks(12, "[coordination]\nmax_active = 3\n");
    for number in 0..4 {
        let clone = format!("controller{number}");
        team.join(&clone);
        team.git(&clone, &["config", "user.name", "alice"]);
    }
    let answers = at_once(4, |number| {
        let task = |n| format!("many/T{:03}", number * 3 + n);
        let tasks = [task(1), task(2), task(3)];
        team.take(
            &format!("controller{number}"),
            &tasks.each_ref().map(String::as_str),
        )
    });
    let all: Vec<String> = answers.iter().flat_map(|a| results(&a.json())).collect();
    assert_eq!(all.iter().filter(|result| *result == "limit").count(), 9);
    let list = team.list("controller0");
    assert_eq!(active(&list).len(), 3);

    // The limit is for each owner, and a claim that ended makes room.
    team.join("bob");
    let free = (1..=12).map(|n| format!("many/T{n:03}"));
    let mut free = free.filter(|task| !active(&list).iter().any(|claim| claim["task"] == **task));
    team.taken("bob", &free.next().unwrap());
    let first = active(&list)[0]["id"].as_str().unwrap();
    team.claim("controller0", &["release", first])
        .assert_code(0);
    team.taken("controller1", &free.next().unwrap());
}

// [test:claims/fr-006#1]
mod a_lost_connection {
    use super::*;

    /// The remote accepts a push and breaks down before it says so.
    fn break_once(team: &Team, and_then: &str) {
        let script = format!(
            "[ \"$1\" = committed ] || exit 0\n[ -e broke ] && exit 0\ntouch broke\n{and_then}\nkill -9 $PPID"
        );
        team.hook("reference-transaction", &script);
    }

    #[test]
    fn after_the_push_does_not_lose_or_double_the_claim() {
        let team = Team::new();
        team.join("alice");
        break_once(&team, "");
        let result = team.take("alice", &["login/T001"]);
        result.assert_code(0);
        assert!(team.path().join("remote.git/broke").exists());
        assert_eq!(results(&result.json()), ["claimed"]);
        assert_eq!(team.entries(), 1);
    }

    #[test]
    fn that_lasts_is_unknown_and_a_retry_finds_the_claim() {
        let team = Team::new();
        team.join("alice");
        break_once(&team, "mv \"$PWD\" \"$PWD.away\"");
        let args = ["take", "login/T001", "--wait", "0", "--json"];
        let result = team.claim("alice", &args);
        result.assert_code(2);
        let answer = result.json();
        assert_eq!(answer["state"], "unknown");
        assert_eq!(results(&answer).len(), 0);
        let request = answer["request"].as_str().unwrap();

        let args = ["take", "login/T001", "--request", request, "--json"];
        // Still away: this is an error and no claim.
        team.claim("alice", &args).assert_code(2);
        std::fs::rename(
            team.path().join("remote.git.away"),
            team.path().join("remote.git"),
        )
        .unwrap();
        let first = team.claim("alice", &args);
        first.assert_code(0);
        assert_eq!(id(&first.json()), format!("{request}-1"));
        assert_eq!(id(&team.claim("alice", &args).json()), id(&first.json()));
        assert_eq!(team.entries(), 1);

        // Without the request, it is a question of somebody else.
        let other = team.take("alice", &["login/T001"]);
        other.assert_code(1);
        // The same request for something else is a mistake.
        let args = ["take", "login/T002", "--request", request];
        team.claim("alice", &args).assert_code(2);
    }

    #[test]
    fn before_the_push_is_an_error() {
        let team = Team::new();
        team.join("alice");
        team.git("alice", &["remote", "set-url", "origin", "../nowhere.git"]);
        for args in [&["take", "login/T001"][..], &["list"]] {
            let result = team.claim("alice", args);
            result.assert_code(2);
            assert!(result.stderr().contains("cannot be asked"), "{result}");
            assert_eq!(result.stdout(), "");
        }
    }
}

// [test:claims/fr-007#1]
mod the_end_of_a_claim {
    use super::*;

    #[test]
    fn is_a_release_by_its_owner() {
        let team = Team::new();
        team.join("alice");
        team.join("bob");
        let claim = team.taken("alice", "login/T001");
        let result = team.claim("bob", &["release", &claim, "--json"]);
        result.assert_code(1);
        assert_eq!(results(&result.json()), ["other-owner"]);
        team.claim("alice", &["release", &claim]).assert_code(0);
        let again = team.claim("alice", &["release", &claim, "unknown", "--json"]);
        assert_eq!(results(&again.json()), ["ended", "unknown-claim"]);
        let result = team.take("bob", &["login/T001"]);
        assert_eq!(result.json()["answers"][0]["claim"]["generation"], 2);
    }

    #[test]
    fn is_a_takeover_that_an_old_agent_notices() {
        let team = Team::new();
        team.join("alice");
        team.git("", &["clone", "-q", "remote.git", "second"]);
        team.git("second", &["config", "user.name", "alice"]);
        team.git("second", &["config", "user.email", "alice@example.com"]);
        let request = ["take", "login/T001", "--request", "first", "--json"];
        let old = id(&team.claim("alice", &request).json());
        let args = [
            "takeover",
            "login/T001",
            "--reason",
            "The agent hangs",
            "--json",
        ];
        let result = team.claim("second", &args);
        result.assert_code(0);
        let new = id(&result.json());
        assert_eq!(result.json()["answers"][0]["claim"]["generation"], 2);

        // The old agent has the same owner and cannot end or repeat its claim.
        let result = team.claim("alice", &["release", &old, "--json"]);
        result.assert_code(1);
        assert_eq!(results(&result.json()), ["ended"]);
        let result = team.claim("alice", &request);
        result.assert_code(1);
        assert_eq!(results(&result.json()), ["ended"]);
        assert!(result.stdout().contains(&new), "{result}");

        let list = team.list("alice");
        assert_eq!(list["claims"][0]["state"], "superseded");
        assert_eq!(list["claims"][0]["superseded_by"], *new);
        assert_eq!(list["claims"][1]["reason"], "The agent hangs");
    }

    #[test]
    fn is_a_takeover_from_the_one_who_was_meant() {
        let team = Team::new();
        for name in ["alice", "bob", "carol", "dave"] {
            team.join(name);
        }
        let result = team.claim(
            "bob",
            &["takeover", "login/T001", "--reason", "x", "--json"],
        );
        assert_eq!(results(&result.json()), ["not-claimed"]);
        team.claim("bob", &["takeover", "login/T001", "--reason", " "])
            .assert_code(2);
        team.taken("alice", "login/T001");
        let names = ["bob", "carol", "dave"];
        let all = at_once(3, |number| {
            let args = [
                "takeover",
                "login/T001",
                "--reason",
                "Alice is ill",
                "--json",
            ];
            team.claim(names[number], &args)
        });
        // Whoever read the ledger only after the first takeover replaced that one.
        let won = all.iter().filter(|result| result.code() == 0).count();
        assert_eq!(team.entries(), 1 + won);
        for lost in all.iter().filter(|result| result.code() != 0) {
            assert_eq!(results(&lost.json()), ["changed"], "{lost}");
        }
    }
}

// [test:claims/fr-008#1]
mod a_signature {
    use super::*;

    fn signed_team() -> Team {
        let team = Team::new();
        for name in ["alice", "bob", "eve"] {
            team.join(name);
        }
        let keys = ["alice", "bob"].map(|name| format!("{name} = [\"{}\"]\n", team.key(name)));
        let settings = format!(
            "[coordination]\nrequire_signatures = true\n\n[coordination.members]\n{}",
            keys.concat()
        );
        team.dir.write("seed/specknit.toml", settings);
        team.commit("Demand signatures");
        team
    }

    fn entry(team: &Team, owner: &str, task: &str) -> String {
        let base = team.git("remote.git", &["rev-parse", "main"]);
        let entry = json!({
            "version": 1, "request": format!("{owner}-forged"), "owner": owner,
            "at": "2026-12-28T20:00:00Z", "kind": "take", "base": base,
            "claims": [{
                "id": format!("{owner}-forged-1"), "task": task, "generation": 1,
                "paths": ["src/session.rs"],
                "inputs": {"task": "", "prerequisites": [], "requirements": {}, "files": {}},
            }],
        });
        entry.to_string()
    }

    #[test]
    fn says_who_the_owner_is() {
        let team = signed_team();
        // The name in Git does not matter.
        team.git("alice", &["config", "user.name", "bob"]);
        team.taken("alice", "login/T001");
        let owner = &team.list("bob")["claims"][0]["owner"];
        assert_eq!(*owner, json!({"name": "alice", "confirmed": true}));
    }

    #[test]
    fn is_missing_or_foreign_and_the_command_refuses() {
        let team = signed_team();
        // No key at all, and one that belongs to nobody.
        let result = team.take("eve", &["login/T001"]);
        result.assert_code(2);
        assert!(result.stderr().contains("cannot be signed"), "{result}");
        team.key("eve");
        let result = team.take("eve", &["login/T001"]);
        result.assert_code(2);
        assert!(result.stderr().contains("belongs to nobody"), "{result}");
        assert_eq!(team.entries(), 0);
    }

    #[test]
    fn is_missing_or_foreign_and_the_entry_does_not_count() {
        let team = signed_team();
        team.forge("eve", &entry(&team, "alice", "login/T002"), false);
        team.forge("bob", &entry(&team, "alice", "login/T002"), true);
        let list = team.list("alice");
        assert_eq!(list["claims"], json!([]));
        let reasons: Vec<_> = list["not_counted"].as_array().unwrap().iter().collect();
        assert_eq!(reasons.len(), 2);
        assert_eq!(reasons[0]["reason"], "it is not signed");
        assert_eq!(reasons[1]["reason"], "bob signed it in the name of alice");
        team.taken("alice", "login/T002");
    }

    #[test]
    fn is_not_needed_by_default_and_the_owner_is_unconfirmed() {
        let team = Team::new();
        team.join("alice");
        team.taken("alice", "login/T001");
        assert_eq!(team.list("alice")["claims"][0]["owner"]["confirmed"], false);
        let text = team.claim("alice", &["list"]);
        assert!(text.stdout().contains("alice (unconfirmed)"), "{text}");
    }

    #[test]
    fn cannot_be_checked_without_ssh_keygen() {
        let team = signed_team();
        team.taken("alice", "login/T001");
        let git = team.dir.run_program("sh", &["-c", "command -v git"]);
        let git = git.stdout().trim().to_string();
        // Only Git is there.
        std::fs::create_dir(team.path().join("bin")).unwrap();
        std::os::unix::fs::symlink(&git, team.path().join("bin/git")).unwrap();
        let bin = team.path().join("bin");
        let config = team.path().join("gitconfig");
        let env = [
            ("PATH", bin.to_str().unwrap()),
            ("GIT_CONFIG_GLOBAL", config.to_str().unwrap()),
            ("GIT_CONFIG_NOSYSTEM", "1"),
        ];
        for args in [&["claim", "list"][..], &["claim", "take", "login/T002"]] {
            let result = team.dir.run_in_with_env("alice", args, &env);
            result.assert_code(2);
            assert!(result.stderr().contains("ssh-keygen"), "{result}");
        }
        assert_eq!(team.entries(), 1);
    }
}

// [test:claims/fr-009#1]
mod the_settings {
    use super::*;

    const KEY: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIMWlTQee5ovcYMOK5D";

    #[test]
    fn come_from_the_main_branch_of_the_remote() {
        let team = Team::with_settings("[coordination]\nmax_active = 1\n");
        team.join("alice");
        team.dir
            .write("alice/specknit.toml", "[coordination]\nmax_active = 9\n");
        let result = team.take("alice", &["login/T001", "login/T002"]);
        assert_eq!(results(&result.json()), ["claimed", "limit"]);
        assert_eq!(team.list("alice")["max_active"], 1);
    }

    #[test]
    fn are_checked() {
        let project = common::Sandbox::new();
        let member =
            |name: &str, key: &str| format!("[coordination.members]\n{name} = [{key:?}]\n");
        for (settings, message) in [
            ("[coordination]\nmax_active = 0\n".to_string(), "nonzero"),
            (
                "[coordination]\nrequire_signatures = true\n".to_string(),
                "members",
            ),
            (member("alice", "AAAA"), "public SSH key"),
            (
                member("alice", &format!("cert-authority {KEY}")),
                "public SSH key",
            ),
            (
                member("alice", &format!("{KEY}\n* {KEY}")),
                "public SSH key",
            ),
            (member("\"a,*\"", KEY), "invalid name"),
            (
                member("alice", KEY) + &format!("bob = [{KEY:?}]\n"),
                "alice has already",
            ),
        ] {
            project.write("specknit.toml", &settings);
            let result = project.run(&["lint"]);
            result.assert_code(2);
            assert!(result.stderr().contains(message), "{settings}\n{result}");
        }
    }

    #[test]
    fn that_are_weaker_are_shown() {
        let team = Team::new();
        let settings = |is_required: bool, key: &str| {
            format!(
                "[coordination]\nrequire_signatures = {is_required}\n[coordination.members]\nalice = [{key:?}]\n"
            )
        };
        team.dir.write("seed/specknit.toml", settings(true, KEY));
        team.commit("Demand signatures");
        team.dir
            .write("seed/specknit.toml", settings(false, &format!("{KEY}x")));
        let args = ["policy", "diff", "--base", "origin/main", "--json"];
        let result = team.dir.run_in("seed", &args).json();
        let weakened = result["weakened"].as_array().unwrap().iter();
        let weakened: Vec<_> = weakened.map(|change| change["code"].clone()).collect();
        for code in ["coordination.require_signatures", "coordination.members"] {
            assert!(weakened.contains(&json!(code)), "{result:#}");
        }
    }
}

// [test:claims/fr-010#1]
mod the_network {
    use super::*;

    fn code(path: &Path, found: &mut Vec<(String, String)>) {
        if path.is_dir() {
            for entry in std::fs::read_dir(path).unwrap() {
                code(&entry.unwrap().path(), found);
            }
            return;
        }
        let text = std::fs::read_to_string(path).unwrap();
        let lines = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"));
        let lines: Vec<&str> = lines.collect();
        let name = path.strip_prefix(env!("CARGO_MANIFEST_DIR")).unwrap();
        found.push((name.display().to_string(), lines.join("\n")));
    }

    fn sources(directory: &str) -> Vec<(String, String)> {
        let mut found = Vec::new();
        code(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join(directory),
            &mut found,
        );
        assert!(!found.is_empty());
        found
    }

    #[test]
    fn is_unknown_to_the_rules() {
        for (file, code) in sources("src/ledger") {
            for word in ["git", "remote", "std::process", "std::fs", "std::net"] {
                assert!(!code.to_lowercase().contains(word), "{file} has {word}");
            }
        }
    }

    #[test]
    fn is_used_by_one_module_for_one_command() {
        for (file, code) in sources("src") {
            if file.starts_with("src/remote/") {
                continue;
            }
            for word in [
                "\"fetch\"",
                "\"push\"",
                "\"ls-remote\"",
                "\"clone\"",
                "\"pull\"",
            ] {
                assert!(!code.contains(word), "{file} has {word}");
            }
            let is_command = file.starts_with("src/claim/");
            assert!(is_command || !code.contains("crate::remote"), "{file}");
        }
    }

    #[test]
    fn is_not_needed_by_the_plan() {
        let team = Team::new();
        team.join("alice");
        team.taken("alice", "login/T001");
        team.git("alice", &["remote", "set-url", "origin", "../nowhere.git"]);
        for args in [&["tasks", "ready", "--all"][..], &["lint"]] {
            team.dir.run_in("alice", args).assert_code(0);
        }
    }
}

// [test:claims/fr-011#1]
#[test]
fn the_list_shows_who_has_what() {
    let team = Team::new();
    team.join("alice");
    team.join("bob");
    let empty = team.claim("bob", &["list"]);
    empty.assert_code(0);
    assert!(empty.stdout().contains("no claims"), "{empty}");
    let args = [
        "take",
        "login/T001",
        "--worker",
        "claude",
        "--session",
        "s1",
    ];
    team.claim("alice", &args).assert_code(0);
    let result = team.claim("bob", &["list"]);
    result.assert_code(0);
    for text in [
        "login/T001  active, alice",
        "generation 1",
        "worker claude, session s1",
        "src/login.rs",
    ] {
        assert!(result.stdout().contains(text), "{result}");
    }
    let list = team.list("bob");
    let claim = list["claims"][0]["id"].as_str().unwrap();
    team.claim("alice", &["release", claim]).assert_code(0);
    assert!(team.claim("bob", &["list"]).stdout().contains("no claims"));
    assert!(
        team.claim("bob", &["list", "--all"])
            .stdout()
            .contains("released")
    );
}

// [test:claims/fr-012#1]
#[test]
fn a_claim_keeps_what_it_relies_on() {
    let team = Team::new();
    let bindings = "[[bindings]]
requirements = [\"FR-001\"]
inputs = [\"api/**\"]
";
    team.dir
        .write("seed/specs/001-login/bindings.toml", bindings);
    team.dir.write("seed/api/login.json", "{}");
    let tasks = team.dir.read("seed/specs/002-billing/tasks.md");
    let tasks = tasks.replace("invoice.rs", "invoice.rs (FR-001)");
    team.dir.write("seed/specs/002-billing/tasks.md", tasks);
    team.commit("Name the requirement");
    team.join("alice");
    let inputs = |task: &str| {
        let result = team.take("alice", &[task]);
        result.assert_code(0);
        let answer = result.json();
        team.claim("alice", &["release", &id(&answer)])
            .assert_code(0);
        answer["answers"][0]["claim"]["inputs"].clone()
    };
    let before = inputs("billing/T001");
    let requirements = before["requirements"].as_object().unwrap();
    // Also what the requirement relies on.
    let keys: Vec<_> = requirements.keys().collect();
    assert_eq!(keys, ["req:billing/fr-001", "req:login/fr-001"]);

    // And the files that somebody bound to one of them.
    let files: Vec<_> = before["files"].as_object().unwrap().keys().collect();
    assert_eq!(files, ["api/login.json"]);

    // A new line break is no change, and another word is one.
    let spec = team.dir.read("seed/specs/001-login/spec.md");
    team.dir.write(
        "seed/specs/001-login/spec.md",
        spec.replace("MUST do", "MUST\ndo"),
    );
    team.commit("Break a line");
    assert_eq!(inputs("billing/T001"), before);
    team.dir.write(
        "seed/specs/001-login/spec.md",
        spec.replace("MUST do", "MUST never do"),
    );
    team.commit("Change a requirement");
    let after = inputs("billing/T001");
    assert_eq!(
        after["requirements"]["req:billing/fr-001"],
        before["requirements"]["req:billing/fr-001"]
    );
    assert_ne!(
        after["requirements"]["req:login/fr-001"],
        before["requirements"]["req:login/fr-001"]
    );
    assert_eq!(after["task"], before["task"]);
}
