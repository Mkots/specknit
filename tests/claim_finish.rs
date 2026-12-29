//! `specknit claim submit`, `finish`, `doctor` and `audit`, with several clones of a bare
//! repository.

mod common;

use std::thread;

use serde_json::{Value, json};

use common::integration::Works;
#[cfg(unix)]
use common::integration::{guard, meanwhile, specknit};
use common::team::results;

/// The states of all claims, by task.
#[track_caller]
fn states(works: &Works, clone: &str) -> Vec<String> {
    let list = works.list(clone);
    let claims = list["claims"].as_array().unwrap();
    let state = |claim: &Value| {
        let [task, state] = ["task", "state"].map(|name| claim[name].as_str().unwrap());
        format!("{task} {state}")
    };
    claims.iter().map(state).collect()
}

const CHECKED: &str = "minimum_enforcement = \"checked\"";

// [test:integration/fr-004#1]
mod submitted_work {
    use super::*;

    #[test]
    fn is_out_of_the_hands_of_its_owner() {
        let works = Works::with(&format!("{CHECKED}\nmax_active = 1"));
        let claim = works.work("alice", "login/T001", "src/login.rs");
        let commit = works.head("alice");
        let result = works.claim("alice", &["submit", &claim]);
        result.assert_code(0);
        let branch = format!("specknit/submitted/{claim}");
        assert_eq!(works.git("remote.git", &["rev-parse", &branch]), commit);
        assert_eq!(states(&works, "alice"), ["login/T001 submitted"]);

        // It does not count for the limit, and still keeps its files.
        assert_eq!(
            results(&works.take("alice", &["billing/T002"]).json()),
            ["overlap"]
        );
        works.taken("alice", "login/T002");

        for args in [
            &["release", &claim][..],
            &["renew", &claim],
            &["widen", &claim, "--path", "a.rs", "--reason", "r"],
        ] {
            let result = works.claim("alice", &[args, &["--json"]].concat());
            result.assert_code(1);
            assert_eq!(results(&result.json()), ["submitted"], "{args:?}");
        }
        let takeover = ["takeover", "login/T001", "--reason", "r", "--json"];
        let result = works.claim("bob", &takeover);
        assert_eq!(results(&result.json()), ["submitted"]);

        // Its owner can hand another commit over instead.
        let commit = works.change("alice", "src/login.rs");
        works.claim("alice", &["submit", &claim]).assert_code(0);
        assert_eq!(works.git("remote.git", &["rev-parse", &branch]), commit);
    }

    #[test]
    fn can_be_taken_back() {
        let works = Works::with(CHECKED);
        let claim = works.work("alice", "login/T001", "src/login.rs");
        works.claim("alice", &["submit", &claim]).assert_code(0);
        let result = works.claim("bob", &["withdraw", &claim, "--json"]);
        assert_eq!(results(&result.json()), ["no-reason"]);
        let reason = ["withdraw", &claim, "--reason", "The tests fail"];
        works.claim("ci", &reason).assert_code(0);
        assert_eq!(states(&works, "alice"), ["login/T001 active"]);
        let branches = works.git("remote.git", &["branch", "--list", "specknit/submitted/*"]);
        assert_eq!(branches, "");
        assert_eq!(works.claim("alice", &["withdraw", &claim]).code(), 1);
        works.change("alice", "src/login.rs");
        works.claim("alice", &["submit", &claim]).assert_code(0);
    }

    #[test]
    fn has_to_fit_its_claim() {
        let works = Works::open();
        let claim = works.work("alice", "login/T001", "src/login.rs");
        works.change("alice", "src/other.rs");
        let before = works.state();
        let result = works.claim("alice", &["submit", &claim, "--json"]);
        result.assert_code(1);
        let problem = &result.json()["check"]["problems"][0];
        assert_eq!(problem["file"], "src/other.rs", "{result}");
        works
            .dir
            .write("alice/src/login.rs", "// not committed yet\n");
        let result = works.claim("alice", &["submit", &claim]);
        result.assert_code(2);
        assert!(result.stderr().contains("in no commit"), "{result}");
        assert_eq!(works.state(), before);
    }
}

// [test:integration/fr-005#1]
mod finished_work {
    use super::*;

    #[test]
    fn moves_the_main_branch_to_the_checked_commit() {
        let works = Works::open();
        let claim = works.work("alice", "login/T001", "src/login.rs");
        let (base, commit) = (works.main(), works.head("alice"));
        let result = works.finish("alice", &[&claim, "--request", "done"]);
        result.assert_code(0);
        let answer = result.json();
        assert_eq!(answer["level"], "advisory", "{answer:#}");
        assert_eq!(answer["attested"], false);
        assert_eq!(works.main(), commit);
        let entry = works.git("remote.git", &["show", "specknit/claims:entry.json"]);
        let entry: Value = serde_json::from_str(&entry).unwrap();
        assert_eq!(entry["base"], base, "{entry:#}");
        assert_eq!(entry["candidate"], commit);
        assert_eq!(entry["claims"][0]["generation"], 1);
        assert_eq!(entry["gate"]["profile"], "ci");
        assert_eq!(entry["gate"]["requirements"], 2);

        // The answer got lost, and somebody asks again.
        let before = works.state();
        let again = works.finish("alice", &[&claim, "--request", "done"]);
        again.assert_code(0);
        assert_eq!(results(&again.json()), ["finished"]);
        let other = works.finish("alice", &[&claim]);
        other.assert_code(2);
        assert_eq!(works.state(), before);
    }

    #[test]
    fn is_judged_before_anything_is_sent() {
        let works = Works::open();
        let claim = works.work("alice", "login/T001", "src/login.rs");
        let before = works.state();

        // The gate does not pass.
        works.dir.write("alice/src/login.rs", "fn login() {}\n");
        works.git("alice", &["commit", "-qam", "Lose the tag"]);
        let result = works.finish("alice", &[&claim]);
        result.assert_code(1);
        assert_eq!(
            result.json()["gate"]["findings"][0]["check"],
            "trace",
            "{result}"
        );
        works.git("alice", &["reset", "-q", "--hard", "HEAD~1"]);

        // A file that nobody claimed, and somebody else's work.
        works.change("alice", "src/other.rs");
        let result = works.finish("alice", &[&claim]);
        result.assert_code(1);
        let problem = &result.json()["check"]["problems"][0];
        assert_eq!(problem["problem"], "out-of-scope", "{result}");
        works.git("alice", &["reset", "-q", "--hard", "HEAD~1"]);
        works.git("bob", &["pull", "-q", "../alice", "HEAD"]);
        assert_eq!(works.finish("bob", &["no-such-claim"]).code(), 1);

        // Another commit arrived first.
        works.git("seed", &["pull", "-q", "origin", "main"]);
        works.dir.write("seed/README.md", "Hello\n");
        works.commit("Say hello");
        let result = works.finish("alice", &[&claim]);
        result.assert_code(1);
        assert_eq!(results(&result.json()), ["main-moved"]);
        assert_eq!(works.tip(), before[1]);
        works.git("alice", &["pull", "-q", "--rebase", "origin", "main"]);
        works.finish("alice", &[&claim]).assert_code(0);
        assert_eq!(works.main(), works.head("alice"));
    }

    #[test]
    fn needs_a_claim_that_is_current() {
        let works = Works::open();
        let claim = works.work("alice", "login/T001", "src/login.rs");
        // The requirement of the task changes, and so do its tag and its task.
        for file in [
            "specs/001-login/spec.md",
            "specs/001-login/tasks.md",
            "specs/002-billing/spec.md",
            "src/login.rs",
        ] {
            let path = format!("seed/{file}");
            works.dir.write(
                &path,
                works
                    .dir
                    .read(&path)
                    .replace("login/fr-001#1", "login/fr-001#2"),
            );
        }
        works.commit("Change the requirement");
        works.git("alice", &["pull", "-q", "--rebase", "origin", "main"]);
        let result = works.finish("alice", &[&claim]);
        result.assert_code(1);
        let problem = &result.json()["check"]["problems"][0];
        assert_eq!(problem["problem"], "stale", "{result}");
        works.claim("alice", &["renew", &claim]).assert_code(0);
        works.finish("alice", &[&claim]).assert_code(0);
    }

    #[test]
    fn contains_what_was_submitted() {
        let works = Works::with(CHECKED);
        let claim = works.work("alice", "login/T001", "src/login.rs");
        works.claim("alice", &["submit", &claim]).assert_code(0);
        // Bob is faster with a task of his own.
        let other = works.work("bob", "login/T002", "src/session.rs");
        works.claim("bob", &["submit", &other]).assert_code(0);
        works.check_out("ci", &other);
        works.finish("ci", &[&other]).assert_code(0);

        works.git("ci", &["checkout", "-q", "main"]);
        let result = works.finish("ci", &[&claim]);
        assert_eq!(
            result.code(),
            2,
            "main is behind, so nothing is there\n{result}"
        );
        works.check_out("ci", &claim);
        let result = works.finish("ci", &[&claim]);
        assert_eq!(results(&result.json()), ["main-moved"]);
        works.git("ci", &["merge", "-q", "-S", "--no-edit", "origin/main"]);
        let result = works.finish("ci", &[&claim]);
        result.assert_code(0);
        assert_eq!(result.json()["attested"], true);
        assert_eq!(result.json()["level"], "checked");
        let expected = ["login/T001 finished", "login/T002 finished"];
        assert_eq!(states(&works, "bob"), expected);
        works.claim("alice", &["audit"]).assert_code(0);
    }

    #[test]
    fn is_what_its_owner_submitted() {
        let works = Works::with(CHECKED);
        let claim = works.work("alice", "login/T001", "src/login.rs");
        works.claim("alice", &["submit", &claim]).assert_code(0);
        // Bob adds something to the branch, which everybody can push to.
        works.check_out("bob", &claim);
        works.change("bob", "src/login.rs");
        let branch = format!("HEAD:refs/heads/specknit/submitted/{claim}");
        works.git("bob", &["push", "-q", "origin", &branch]);
        works.check_out("ci", &claim);
        let before = works.state();
        let result = works.finish("ci", &[&claim]);
        result.assert_code(1);
        let problem = &result.json()["check"]["problems"][0];
        assert_eq!(problem["commit"], works.head("ci"), "{result}");
        assert_eq!(works.state(), before);
    }

    #[test]
    fn can_get_reviews_after_it_was_submitted() {
        let works = Works::with(CHECKED);
        let claim = works.work("alice", "login/T001", "src/login.rs");
        works.claim("alice", &["submit", &claim]).assert_code(0);
        works.check_out("bob", &claim);
        works.change("bob", ".specify/change-reviews/bob.json");
        let branch = format!("HEAD:refs/heads/specknit/submitted/{claim}");
        works.git("bob", &["push", "-q", "origin", &branch]);
        works.check_out("ci", &claim);
        works.finish("ci", &[&claim]).assert_code(0);
    }

    #[test]
    fn never_arrives_without_an_entry_that_counts() {
        let works = Works::open();
        // The claim is about another branch, which the main one does not have.
        works.change("alice", "README.md");
        works.git("alice", &["push", "-q", "origin", "HEAD:refs/heads/dev"]);
        works.git("alice", &["checkout", "-q", "-B", "work", "origin/main"]);
        let result = works.claim(
            "alice",
            &["take", "login/T001", "--branch", "dev", "--json"],
        );
        let claim = common::team::id(&result.json());
        works.change("alice", "src/login.rs");
        let before = works.state();
        let result = works.finish("alice", &[&claim]);
        result.assert_code(2);
        assert!(result.stderr().contains("older than the claim"), "{result}");
        assert_eq!(works.state(), before);
    }

    #[test]
    fn can_be_about_no_task() {
        let works = Works::open();
        works.taken("bob", "login/T001");
        works.change("alice", "docs.md");
        let without = ["--without-claim", "Describe the login"];
        works.finish("alice", &without).assert_code(0);
        assert_eq!(works.main(), works.head("alice"));
        works.change("alice", "src/login.rs");
        let before = works.state();
        let result = works.finish("alice", &without);
        result.assert_code(1);
        assert_eq!(results(&result.json()), ["overlap"]);
        assert_eq!(works.state(), before);
    }

    #[cfg(unix)]
    #[test]
    fn stays_away_if_the_claim_goes_while_a_hook_runs() {
        let works = Works::open();
        let claim = works.work("alice", "login/T001", "src/login.rs");
        let main = works.main();
        let takeover = specknit("takeover login/T001 --reason 'Alice is away'");
        works.hook("pre-receive", &meanwhile(&works, "bob", &takeover));
        let result = works.finish("alice", &[&claim]);
        result.assert_code(1);
        assert_eq!(results(&result.json()), ["ended"], "{result}");
        assert_eq!(works.main(), main);
        assert_eq!(works.entries(), 2, "only what Bob did");
    }

    #[cfg(unix)]
    #[test]
    fn stays_away_if_the_main_branch_moves_while_a_hook_runs() {
        let works = Works::open();
        let claim = works.work("alice", "login/T001", "src/login.rs");
        works.change("bob", "README.md");
        let ledger = works.tip();
        let push = "git push origin HEAD:refs/heads/main";
        works.hook("pre-receive", &meanwhile(&works, "bob", push));
        let result = works.finish("alice", &[&claim]);
        result.assert_code(1);
        assert_eq!(results(&result.json()), ["main-moved"], "{result}");
        assert_eq!(works.state(), [works.head("bob"), ledger]);
    }

    #[test]
    fn arrives_from_four_clones_at_once() {
        let works = Works::open();
        works.join("carol");
        let tasks = [
            ("alice", "login/T001", "src/login.rs"),
            ("bob", "login/T002", "src/session.rs"),
            ("carol", "billing/T001", "src/billing/invoice.rs"),
        ];
        let claims: Vec<_> = tasks
            .iter()
            .map(|(name, task, file)| (*name, works.work(name, task, file)))
            .collect();
        works.change("ci", "README.md");
        thread::scope(|scope| {
            let without = ["--without-claim".to_string(), "Say hello".to_string()];
            let claims = claims.iter().map(|(name, id)| (*name, vec![id.clone()]));
            for (name, args) in claims.chain([("ci", without.to_vec())]) {
                let works = &works;
                scope.spawn(move || {
                    let args: Vec<&str> = args.iter().map(String::as_str).collect();
                    // Three others can be faster, each of them once.
                    for _ in 0..4 {
                        let result = works.finish(name, &args);
                        if result.code() == 0 {
                            return;
                        }
                        assert_eq!(results(&result.json()), ["main-moved"], "{result}");
                        works.git(name, &["pull", "-q", "--rebase", "origin", "main"]);
                    }
                    panic!("{name} never got through");
                });
            }
        });
        let audit = works.claim("alice", &["audit", "--json"]);
        audit.assert_code(0);
        let integrated = audit.json()["integrated"].as_array().unwrap().len();
        assert_eq!(integrated, 4);
        let finished = states(&works, "bob");
        assert!(finished.iter().all(|task| task.ends_with("finished")));
    }
}

// [test:integration/fr-006#1]
mod the_level {
    use super::*;

    #[test]
    fn needs_a_verifier() {
        let works = Works::with(CHECKED);
        let claim = works.work("alice", "login/T001", "src/login.rs");
        let before = works.state();
        let result = works.finish("alice", &[&claim]);
        result.assert_code(2);
        assert!(result.stderr().contains("`checked`"), "{result}");
        assert!(result.stderr().contains("a verifier (ci)"), "{result}");
        assert_eq!(works.state(), before);

        // Not even a push past the command counts.
        let commit = works.head("alice");
        let entry = works.verdict("alice", &claim, &commit).to_string();
        let entry = works.forged("alice", &entry, true);
        works.push("alice", &commit, Some(&entry)).unwrap();
        let list = works.list("bob");
        let reason = list["not_counted"][0]["reason"].as_str().unwrap();
        assert!(reason.contains("checked"), "{list:#}");
        assert_eq!(works.claim("bob", &["audit"]).code(), 1);
    }

    #[test]
    fn is_that_of_the_base() {
        let works = Works::with(CHECKED);
        // Bob makes himself a verifier in the change that he wants to have.
        works.join("other");
        let bob = works.key("other");
        let text = works.dir.read("bob/specknit.toml");
        let text = text.replace("checked", "advisory");
        let text = format!("{text}other = [{bob:?}]\n");
        works.dir.write("bob/specknit.toml", text);
        works.git("bob", &["commit", "-qam", "Trust me"]);
        let before = works.state();
        let args = ["--without-claim", "New settings"];
        let result = works.finish("bob", &args);
        result.assert_code(2);
        assert!(result.stderr().contains("`checked`"), "{result}");
        assert_eq!(works.state(), before);
    }

    #[test]
    fn opens_no_finished_task_again() {
        let works = Works::with("");
        let claim = works.work("alice", "login/T001", "src/login.rs");
        works.finish("alice", &[&claim]).assert_code(0);
        // Alice leaves, and the level goes up.
        let people = works.people.clone();
        let lines = people.lines().filter(|line| !line.starts_with("alice"));
        let people: Vec<&str> = lines.collect();
        let text = format!(
            "[coordination]\n{CHECKED}\nrequire_signatures = true\n{}\n",
            people.join("\n")
        );
        works.dir.write("seed/specknit.toml", text);
        works.git("seed", &["stash", "-q"]);
        works.git("seed", &["pull", "-q", "origin", "main"]);
        works.git("seed", &["stash", "pop", "-q"]);
        works.commit("Alice leaves");
        let list = works.list("bob");
        assert_eq!(list["claims"][0]["state"], "finished", "{list:#}");
        assert_eq!(list["not_counted"].as_array().map(Vec::len), Some(0));
        let ready = works.take("bob", &["login/T003"]);
        assert_eq!(results(&ready.json()), ["claimed"], "{ready}");
    }

    #[test]
    fn opens_no_task_again_that_was_taken_over() {
        let works = Works::with(&format!("{CHECKED}\nrequire_signatures = true"));
        works.taken("alice", "login/T001");
        let takeover = ["takeover", "login/T001", "--reason", "r", "--json"];
        let claim = common::team::id(&works.claim("bob", &takeover).json());
        works.change("bob", "src/login.rs");
        works.claim("bob", &["submit", &claim]).assert_code(0);
        works.check_out("ci", &claim);
        works.finish("ci", &[&claim]).assert_code(0);
        // Bob leaves.
        works.git("ci", &["checkout", "-q", "main"]);
        works.git("ci", &["pull", "-q", "origin", "main"]);
        let text = works.dir.read("ci/specknit.toml");
        let lines = text.lines().filter(|line| !line.starts_with("bob"));
        let text: Vec<&str> = lines.collect();
        works.dir.write("ci/specknit.toml", text.join("\n"));
        works.git("ci", &["commit", "-qam", "Bob leaves"]);
        works
            .finish("ci", &["--without-claim", "Bob leaves"])
            .assert_code(0);
        let list = works.list("alice");
        assert_eq!(list["claims"][1]["state"], "finished", "{list:#}");
        works.claim("alice", &["audit"]).assert_code(0);
    }

    #[test]
    fn is_not_that_of_an_old_commit() {
        let works = Works::with(&format!("{CHECKED}\nrequire_signatures = true"));
        let old = works.git("alice", &["rev-list", "--max-parents=0", "HEAD"]);
        // The first claim says that the main branch had the new settings by then.
        works.taken("bob", "login/T002");
        let commit = works.change("alice", "README.md");
        works.push("alice", &commit, None).unwrap();
        let from = ["--without-claim", "Mine", "--merged", "--from", &old];
        let result = works.finish("alice", &from);
        result.assert_code(2);
        assert!(result.stderr().contains("`checked`"), "{result}");

        // Nor does it help to write the entries by hand.
        let next = works.git("alice", &["rev-list", "--reverse", "HEAD"]);
        let next = next.lines().nth(1).unwrap().to_string();
        let take = json!({
            "version": 1, "request": "eve", "owner": "eve", "at": "2026-12-29T00:00:00Z",
            "kind": "take", "base": old,
            "claims": [{"id": "eve-1", "task": "login/T001", "generation": 1, "paths": [], "inputs": {}}]
        });
        works.forge("alice", &take.to_string(), false);
        let mut finish = works.verdict("eve", "eve-1", &next);
        finish["base"] = json!(old);
        let empty = "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        finish["policy"] = json!(empty);
        works.forge("alice", &finish.to_string(), false);
        let list = works.list("bob");
        assert_eq!(
            list["not_counted"].as_array().map(Vec::len),
            Some(2),
            "{list:#}"
        );
        let ready = works.take("alice", &["login/T001"]);
        assert_eq!(results(&ready.json()), ["claimed"], "{ready}");
        assert_eq!(works.claim("bob", &["audit"]).code(), 1);
    }

    #[test]
    fn above_the_remote_stops_the_verifier() {
        let works = Works::with("minimum_enforcement = \"enforced\"");
        let claim = works.work("alice", "login/T001", "src/login.rs");
        works.claim("alice", &["submit", &claim]).assert_code(0);
        works.check_out("ci", &claim);
        let before = works.state();
        let result = works.finish("ci", &[&claim]);
        result.assert_code(2);
        assert!(result.stderr().contains("has no hook"), "{result}");
        assert_eq!(works.state(), before);
        let probe = works.git("remote.git", &["branch", "--list", "specknit/probe"]);
        assert_eq!(probe, "", "the probe is cleaned up");
    }

    #[test]
    fn of_a_forge_is_only_a_statement() {
        let works = Works::with("minimum_enforcement = \"enforced\"\nenforced_by = \"forge\"");
        let claim = works.work("alice", "login/T001", "src/login.rs");
        works.claim("alice", &["submit", &claim]).assert_code(0);
        works.check_out("ci", &claim);
        let result = works.finish("ci", &[&claim]);
        result.assert_code(0);
        let answer = result.json();
        assert_eq!(answer["level"], "enforced");
        let statement = answer["statement"].as_str().unwrap();
        assert!(statement.contains("cannot check it"), "{answer:#}");
    }
}

// [test:integration/fr-007#1]
mod the_doctor {
    use super::*;

    #[track_caller]
    fn assert_guard(works: &Works, code: i32, guard: &str) {
        let before = works.state();
        let result = works.claim("alice", &["doctor", "--json"]);
        result.assert_code(code);
        assert_eq!(result.json()["guard"], guard, "{result}");
        assert_eq!(works.state(), before);
        let probe = works.git("remote.git", &["branch", "--list", "specknit/probe"]);
        assert_eq!(probe, "");
    }

    #[test]
    fn finds_a_remote_without_a_hook() {
        assert_guard(&Works::open(), 0, "nothing");
        let works = Works::with("minimum_enforcement = \"enforced\"");
        assert_guard(&works, 1, "nothing");
    }

    #[cfg(unix)]
    #[test]
    fn is_not_misled_by_a_probe_that_stayed() {
        let works = Works::with("minimum_enforcement = \"enforced\"\nenforced_by = \"forge\"");
        works.git("remote.git", &["config", "receive.denyDeletes", "true"]);
        works.git(
            "remote.git",
            &["config", "receive.denyNonFastForwards", "true"],
        );
        for _ in 0..2 {
            let result = works.claim("alice", &["doctor", "--json"]);
            result.assert_code(1);
            assert_eq!(result.json()["guard"], "nothing", "{result}");
            let commit = works.change("bob", "README.md");
            works.push("bob", &commit, None).unwrap();
        }
    }

    #[test]
    fn names_a_branch_that_git_confuses_with_its_own() {
        let works = Works::open();
        let decoy = "HEAD:refs/heads/refs/heads/specknit/claims";
        works.git("bob", &["push", "-q", "origin", decoy]);
        let result = works.take("alice", &["login/T001"]);
        result.assert_code(2);
        assert!(result.stderr().contains("Git confuses"), "{result}");
    }

    #[cfg(unix)]
    #[test]
    fn tells_a_whole_hook_from_half_of_it() {
        let works = Works::enforced();
        assert_guard(&works, 0, "hook");
        works.hook("reference-transaction", "exit 0");
        assert_guard(&works, 1, "no-lock");
        works.guard();
        works.hook("pre-receive", "exit 0");
        // Without its first part, the hook refuses and explains nothing.
        assert_guard(&works, 1, "rights");
        let other = format!("{} --branch other", guard("pre-receive"));
        works.guard();
        works.hook("pre-receive", &other);
        works.git("remote.git", &["branch", "other", "main"]);
        assert_guard(&works, 1, "other-branch");
    }

    #[cfg(unix)]
    #[test]
    fn does_not_take_missing_rights_for_a_hook() {
        let works = Works::with("minimum_enforcement = \"enforced\"");
        works.hook("pre-receive", "echo 'You may not push' >&2; exit 1");
        assert_guard(&works, 1, "rights");
    }
}

// [test:integration/fr-008#1]
mod the_audit {
    use super::*;

    #[test]
    fn finds_the_race_that_remains_on_checked() {
        let works = Works::with(CHECKED);
        works.git("alice", &["config", "commit.gpgsign", "true"]);
        let claim = works.work("alice", "login/T001", "src/login.rs");
        // CI looks at the change, and then the claim goes to Bob.
        works
            .claim("alice", &["check", &claim, "--commits"])
            .assert_code(0);
        let takeover = ["takeover", "login/T001", "--reason", "Alice is away"];
        works.claim("bob", &takeover).assert_code(0);
        // The forge merges what was green.
        works.git("seed", &["fetch", "-q", "../alice", "HEAD"]);
        let merge = [
            "merge",
            "-q",
            "--no-ff",
            "-m",
            "Merge the login",
            "FETCH_HEAD",
        ];
        works.git("seed", &merge);
        works.git("seed", &["push", "-q", "origin", "HEAD:refs/heads/main"]);

        let result = works.claim("bob", &["audit", "--json"]);
        result.assert_code(1);
        let audit = result.json();
        let found = audit["without_entry"].as_array().unwrap();
        assert_eq!(found.len(), 1, "a merge stands for its commits: {audit:#}");
        assert_eq!(found[0]["title"], "Merge the login");
        // The claim that was withdrawn gets no verdict afterwards either.
        works.git("ci", &["pull", "-q", "origin", "main"]);
        let result = works.finish("ci", &[&claim, "--merged"]);
        assert_eq!(result.code(), 1, "{result}");
    }

    #[test]
    fn accepts_a_verdict_after_the_merge() {
        let works = Works::with(CHECKED);
        let claim = works.work("alice", "login/T001", "src/login.rs");
        works.git("seed", &["fetch", "-q", "../alice", "HEAD"]);
        let merge = [
            "merge",
            "-q",
            "--no-ff",
            "-m",
            "Merge the login",
            "FETCH_HEAD",
        ];
        works.git("seed", &merge);
        works.git("seed", &["push", "-q", "origin", "HEAD:refs/heads/main"]);
        assert_eq!(works.claim("bob", &["audit"]).code(), 1);
        works.git("ci", &["pull", "-q", "origin", "main"]);
        let main = works.main();
        let result = works.finish("ci", &[&claim, "--merged"]);
        result.assert_code(0);
        assert_eq!(works.main(), main);
        let audit = works.claim("bob", &["audit", "--json"]);
        audit.assert_code(0);
        assert_eq!(audit.json()["integrated"][0]["merged"], true);
        assert_eq!(states(&works, "bob"), ["login/T001 finished"]);
    }

    #[test]
    fn finds_what_a_later_merge_has_as_well() {
        let works = Works::open();
        works.taken("alice", "login/T002");
        works.git("seed", &["pull", "-q", "origin", "main"]);
        works.dir.write("seed/direct.md", "Hello\n");
        works.commit("Push directly");
        works.git("seed", &["checkout", "-q", "-b", "side"]);
        works.git("seed", &["commit", "-q", "--allow-empty", "-m", "Side"]);
        works.git("seed", &["checkout", "-q", "-"]);
        works.git("seed", &["merge", "-q", "--no-ff", "-m", "Merge", "side"]);
        works.git("seed", &["push", "-q", "origin", "HEAD:refs/heads/main"]);
        let audit = works.claim("alice", &["audit", "--json"]).json();
        let found = audit["without_entry"].as_array().unwrap().iter();
        let found: Vec<_> = found
            .map(|commit| commit["title"].as_str().unwrap())
            .collect();
        assert_eq!(found, ["Merge", "Push directly"]);
    }

    #[test]
    fn begins_where_somebody_says() {
        let works = Works::open();
        works.claim("alice", &["audit"]).assert_code(0);
        let result = works.claim("alice", &["audit", "--since", "HEAD~1", "--json"]);
        result.assert_code(1);
        let audit = result.json();
        assert_eq!(audit["without_entry"][0]["title"], "Implement");
    }
}

// [test:integration/fr-009#2]
#[test]
fn a_finished_task_releases_those_of_other_features() {
    let works = Works::open();
    let refused = works.take("bob", &["billing/T005"]);
    assert_eq!(results(&refused.json()), ["not-ready"]);
    let claim = works.work("alice", "login/T001", "src/login.rs");
    works.finish("alice", &[&claim]).assert_code(0);
    // The box in the list of tasks is still empty.
    let tasks = works.git("remote.git", &["show", "main:specs/001-login/tasks.md"]);
    assert!(tasks.contains("- [ ] T001"));
    assert_eq!(
        results(&works.take("bob", &["login/T001"]).json()),
        ["not-ready"]
    );
    works.taken("bob", "billing/T005");

    works.claim("alice", &["list"]).assert_code(0);
    let ready = works
        .dir
        .run_in("alice", &["tasks", "ready", "--all", "--json"]);
    ready.assert_code(0);
    let text = ready.stdout();
    assert!(text.contains("login/T003"), "{text}");

    // The other plans agree, for one feature and for all.
    let ids = |list: &Value| -> Vec<String> {
        let tasks = list.as_array().into_iter().flatten();
        let ids = tasks.map(|task| task["id"].as_str().unwrap_or_default().to_string());
        ids.collect()
    };
    let plan = |arguments: &[&str]| {
        let result = works
            .dir
            .run_in("alice", &[&["tasks"], arguments, &["--json"]].concat());
        result.assert_code(0);
        result.json()
    };
    let ready = plan(&["ready", "--feature", "login"]);
    assert_eq!(ids(&ready["completed"]), ["T001"], "{ready:#}");
    assert!(!ids(&ready["ready"]).contains(&"T001".to_string()));
    let ready = plan(&["ready", "--feature", "billing"]);
    assert!(
        ids(&ready["ready"]).contains(&"T005".to_string()),
        "{ready:#}"
    );
    for arguments in [&["waves", "--feature", "login"][..], &["waves", "--all"]] {
        let waves = plan(arguments);
        let mut planned = waves["waves"].as_array().into_iter().flatten();
        assert!(!planned.any(|wave| {
            ids(&wave["tasks"])
                .iter()
                .any(|id| ["T001", "login/T001"].contains(&id.as_str()))
        }));
    }

    // A checked box says no longer that it came too early.
    let tasks = works.dir.read("alice/specs/001-login/tasks.md");
    let tasks = tasks.replace("- [ ] T003", "- [x] T003");
    works.dir.write("alice/specs/001-login/tasks.md", tasks);
    for arguments in [&["ready", "--feature", "login"][..], &["ready", "--all"]] {
        let ready = plan(arguments);
        assert_eq!(ready["review"], json!([]), "{ready:#}");
    }
    let graph = plan(&["graph", "--feature", "login"]);
    let states = graph["tasks"].as_array().into_iter().flatten();
    let first = states.clone().find(|task| task["id"] == "T001");
    assert_eq!(
        first.map(|task| &task["state"]),
        Some(&"completed".into()),
        "{graph:#}"
    );
}

#[test]
fn projects_of_a_repository_accept_each_others_entries() {
    let works = Works::open();
    // The same project once more, in a directory and with settings of its own.
    for file in [
        "specs/001-login/spec.md",
        "specs/001-login/tasks.md",
        ".specify/memory/constitution.md",
        "src/login.rs",
    ] {
        let text = works.dir.read(format!("seed/{file}"));
        works.dir.write(format!("seed/inner/{file}"), text);
    }
    works.dir.write(
        "seed/inner/specknit.toml",
        "[coordination]\nmax_active = 3\n",
    );
    works.commit("Add a project");
    works.git("alice", &["pull", "-q", "origin", "main"]);
    let result = works.claim("alice/inner", &["take", "login/T001", "--json"]);
    let claim = common::team::id(&result.json());
    works.change("alice", "inner/src/login.rs");
    works
        .claim("alice/inner", &["finish", &claim])
        .assert_code(0);
    let list = works.list("bob");
    assert_eq!(list["claims"][0]["state"], "finished", "{list:#}");
    works.claim("bob", &["audit"]).assert_code(0);
}
