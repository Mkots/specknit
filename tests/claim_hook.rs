//! `specknit claim hook`: what a bare repository lets through.
#![cfg(unix)]

mod common;

use serde_json::{Value, json};

use common::integration::{Works, guard, meanwhile, specknit};
use common::team::{LEDGER, results};

const WITHOUT: [&str; 2] = ["--without-claim", "No task"];

/// Alice submitted the work of a task, and `ci` has it. Returns the claim.
#[track_caller]
fn submitted(works: &Works) -> String {
    let claim = works.work("alice", "login/T001", "src/login.rs");
    works.claim("alice", &["submit", &claim]).assert_code(0);
    works.check_out("ci", &claim);
    claim
}

/// Push the commit of `clone` together with an entry, and see that it is refused.
#[track_caller]
fn assert_refused(works: &Works, clone: &str, entry: &Value, is_signed: bool, reason: &str) {
    let commit = works.head(clone);
    let entry = works.forged(clone, &entry.to_string(), is_signed);
    assert_kept(works, reason, || works.push(clone, &commit, Some(&entry)));
}

#[track_caller]
fn assert_kept(works: &Works, reason: &str, push: impl FnOnce() -> Result<String, String>) {
    let before = works.state();
    let error = push().expect_err("the hook refuses it");
    assert!(error.contains(reason), "expected `{reason}`:\n{error}");
    assert_eq!(works.state(), before);
}

// [test:integration/fr-010#1]
mod the_hook {
    use super::*;

    #[test]
    fn lets_the_verdict_of_a_verifier_through() {
        let works = Works::enforced();
        let claim = submitted(&works);
        let result = works.finish("ci", &[&claim]);
        result.assert_code(0);
        assert_eq!(result.json()["level"], "enforced", "{result}");
        assert_eq!(works.main(), works.head("ci"));
        works.claim("bob", &["audit"]).assert_code(0);

        // Other branches are nobody's business, and claims go on.
        works.git("bob", &["push", "-q", "origin", "HEAD:refs/heads/idea"]);
        works.git("bob", &["push", "-q", "origin", ":refs/heads/idea"]);
        works.taken("bob", "login/T002");
    }

    #[test]
    fn refuses_a_main_branch_without_an_entry() {
        let works = Works::enforced();
        submitted(&works);
        let commit = works.head("ci");
        let alone = "refs/heads/main moves only together with a finish entry";
        for name in ["alice", "ci"] {
            assert_kept(&works, alone, || works.push(name, &commit, None));
        }
        // With another entry, it is alone as well.
        let mut release = works.verdict("alice", "x", &commit);
        release["kind"] = json!("release");
        release["claims"] = json!([]);
        assert_refused(&works, "alice", &release, true, "finish entry");

        // A forge that merges in its own way calls only the second part.
        let merge = ["update-ref", "refs/heads/main", &commit];
        assert_kept(&works, alone, || works.try_git("remote.git", &merge));
    }

    #[test]
    fn refuses_a_verdict_that_does_not_fit() {
        let works = Works::enforced();
        works.git("seed", &["pull", "-q", "origin", "main"]);
        let claim = submitted(&works);
        let commit = works.head("ci");
        let good = works.verdict("ci", &claim, &commit);
        let with = |field: &str, value: &str| {
            let mut entry = good.clone();
            entry[field] = json!(value);
            entry
        };

        let alice = with("owner", "alice");
        assert_refused(&works, "alice", &alice, true, "alice is no verifier");
        let borrowed = "alice signed it in the name of ci";
        assert_refused(&works, "alice", &good, true, borrowed);
        assert_refused(&works, "ci", &good, false, "ci is no verifier");

        let main = works.main();
        let other = with("candidate", &main);
        assert_refused(&works, "ci", &other, true, "the verdict is about");
        let older = works.git("remote.git", &["rev-parse", "main~1"]);
        let older = with("base", &older);
        assert_refused(&works, "ci", &older, true, "the verdict is about");
        let settings = with("policy", "sha256:0");
        assert_refused(&works, "ci", &settings, true, "other settings");
        let mut merged = good.clone();
        merged["merged"] = json!(true);
        assert_refused(&works, "ci", &merged, true, "does not have the work yet");
        let mut unknown = good.clone();
        unknown["claims"][0]["id"] = json!("nobody-1");
        assert_refused(&works, "ci", &unknown, true, "has no claim nobody-1");
        let mut generation = good.clone();
        generation["claims"][0]["generation"] = json!(2);
        assert_refused(&works, "ci", &generation, true, "another generation");
        assert_refused(&works, "ci", &json!({"hello": 1}), true, "is no entry");

        // The same entry without a mistake.
        let entry = works.forged("ci", &good.to_string(), true);
        works.push("ci", &commit, Some(&entry)).unwrap();
        assert_eq!(works.main(), commit);
    }

    #[test]
    fn refuses_an_entry_without_the_main_branch() {
        let works = Works::enforced();
        let claim = submitted(&works);
        let entry = works.verdict("ci", &claim, &works.head("ci"));
        let entry = works.forged("ci", &entry.to_string(), true);
        let refspec = format!("{entry}:{LEDGER}");
        let reason = "comes only together with the main branch";
        let push = ["push", "origin", &refspec];
        assert_kept(&works, reason, || works.try_git("ci", &push));
    }

    #[test]
    fn judges_with_the_settings_that_are_there() {
        let works = Works::enforced();
        // Bob brings the key that he signs with along.
        let text = works.dir.read("bob/specknit.toml");
        let bob = works.dir.read("bob.key.pub");
        let lines = text.lines().filter(|line| !line.starts_with("bob"));
        let text: Vec<&str> = lines.collect();
        let text = format!("{}\nbob = [{:?}]\n", text.join("\n"), bob.trim());
        works.dir.write("bob/specknit.toml", text);
        works.git("bob", &["commit", "-qam", "Trust me"]);
        let mut entry = works.verdict("bob", "x", &works.head("bob"));
        entry["claims"] = json!([]);
        entry["reason"] = json!("New settings");
        assert_refused(&works, "bob", &entry, true, "bob is no verifier");
    }

    #[test]
    fn keeps_both_branches() {
        let works = Works::enforced();
        submitted(&works);
        works.git(
            "remote.git",
            &["config", "receive.denyDeleteCurrent", "false"],
        );
        let deleted = "can be deleted";
        for branch in ["main", "specknit/claims"] {
            let gone = format!(":refs/heads/{branch}");
            let push = ["push", "origin", &gone];
            assert_kept(&works, deleted, || works.try_git("ci", &push));
        }
        let shorter = format!("+{LEDGER}~1:{LEDGER}");
        works.git(
            "ci",
            &["fetch", "-q", "origin", &format!("{LEDGER}:{LEDGER}")],
        );
        let push = ["push", "origin", &shorter];
        assert_kept(&works, "only gets longer", || works.try_git("ci", &push));
    }

    #[test]
    fn leaves_the_maintenance_of_git_alone() {
        let works = Works::enforced();
        let claim = submitted(&works);
        let before = works.state();
        works.git("remote.git", &["pack-refs", "--all"]);
        works.git("remote.git", &["gc", "-q", "--prune=now"]);
        assert_eq!(works.state(), before);
        works.finish("ci", &[&claim]).assert_code(0);
        works.git("remote.git", &["pack-refs", "--all"]);
        works.git("alice", &["pull", "-q", "origin", "main"]);
        works.change("alice", "README.md");
        let commit = works.head("alice");
        let alone = "only together with a finish entry";
        assert_kept(&works, alone, || works.push("alice", &commit, None));
    }

    #[test]
    fn closes_the_race_that_a_look_before_the_push_leaves() {
        let works = Works::enforced();
        let claim = submitted(&works);
        let main = works.main();
        // Bob gets the task after the first part of the hook said yes.
        let withdraw = specknit(&format!("withdraw {claim} --reason 'Alice is away'"));
        let takeover = specknit("takeover login/T001 --reason 'Alice is away'");
        let guard = guard("pre-receive").replace("exec ", "");
        let bob = meanwhile(&works, "bob", &format!("{withdraw} && {takeover}"));
        works.hook("pre-receive", &format!("{guard} || exit 1\n{bob}"));
        // The probe of the command would start Bob too early.
        std::fs::create_dir(works.path().join("meanwhile")).unwrap();
        let entry = works.verdict("ci", &claim, &works.head("ci"));
        let entry = works.forged("ci", &entry.to_string(), true);
        std::fs::remove_dir(works.path().join("meanwhile")).unwrap();
        let commit = works.head("ci");
        works.push("ci", &commit, Some(&entry)).unwrap_err();
        assert_eq!(works.main(), main, "{}", works.dir.read("meanwhile/log"));
        let list = works.list("bob");
        assert_eq!(list["claims"][1]["owner"]["name"], "bob", "{list:#}");
        let result = works.finish("ci", &[&claim]);
        assert_eq!(result.code(), 1, "{result}");
    }

    #[test]
    fn looks_at_the_real_settings() {
        let works = Works::enforced();
        // Git can be told to show another commit in place of the main branch.
        let main = works.main();
        works.dir.write("bob/specknit.toml", "");
        works.git("bob", &["commit", "-qam", "No rules"]);
        let weak = format!("HEAD:refs/replace/{main}");
        works.git("bob", &["push", "-q", "origin", &weak]);
        let commit = works.head("bob");
        let alone = "only together with a finish entry";
        assert_kept(&works, alone, || works.push("bob", &commit, None));
    }

    #[test]
    fn keeps_the_names_free_that_specknit_needs() {
        let works = Works::enforced();
        for name in [
            "specknit/probe/x",
            "specknit/claims/x",
            "specknit/submitted/a-1/x",
            "refs/heads/specknit/claims",
        ] {
            let push = ["push", "origin", &format!("HEAD:refs/heads/{name}")];
            assert_kept(&works, "is in the way", || works.try_git("bob", &push));
        }
    }

    #[test]
    fn refuses_settings_that_nobody_can_read() {
        let works = Works::enforced();
        works.dir.write(
            "ci/specknit.toml",
            "[coordination]\nminimum_enforcement = \"enforced\"\n",
        );
        works.git("ci", &["commit", "-qam", "Lose the verifiers"]);
        let result = works.finish("ci", &WITHOUT);
        result.assert_code(2);
        assert!(result.stderr().contains("would stop everybody"), "{result}");
        let mut entry = works.verdict("ci", "x", &works.head("ci"));
        entry["claims"] = json!([]);
        entry["reason"] = json!("No task");
        assert_refused(&works, "ci", &entry, true, "the new settings are broken");
    }

    #[test]
    fn does_nothing_below_the_level() {
        let works = Works::with("minimum_enforcement = \"checked\"");
        works.guard();
        let commit = works.change("alice", "README.md");
        works.push("alice", &commit, None).unwrap();
        assert_eq!(works.main(), commit);
    }

    #[test]
    fn can_be_left_behind_only_through_the_verdict() {
        let works = Works::enforced();
        let text = works.dir.read("ci/specknit.toml");
        works
            .dir
            .write("ci/specknit.toml", text.replace("enforced", "advisory"));
        works.git("ci", &["commit", "-qam", "Less strict"]);
        works.finish("ci", &WITHOUT).assert_code(0);
        works.git("alice", &["pull", "-q", "origin", "main"]);
        let commit = works.change("alice", "README.md");
        works.push("alice", &commit, None).unwrap();
    }

    #[test]
    fn four_clones_share_an_enforced_repository() {
        let works = Works::enforced();
        let alice = works.work("alice", "login/T001", "src/login.rs");
        let bob = works.work("bob", "login/T002", "src/session.rs");
        works.claim("alice", &["submit", &alice]).assert_code(0);
        works.claim("bob", &["submit", &bob]).assert_code(0);
        // A second verifier, who is as fast as the first one.
        works.join("night");
        for (name, value) in [
            ("gpg.format", "ssh".to_string()),
            ("user.name", "ci".to_string()),
            (
                "user.signingkey",
                works.path().join("ci.key").to_str().unwrap().to_string(),
            ),
        ] {
            works.git("night", &["config", name, &value]);
        }
        std::thread::scope(|scope| {
            for (name, claim) in [("ci", &alice), ("night", &bob)] {
                let works = &works;
                scope.spawn(move || {
                    works.check_out(name, claim);
                    for _ in 0..2 {
                        let result = works.finish(name, &[claim]);
                        if result.code() == 0 {
                            return;
                        }
                        assert_eq!(results(&result.json()), ["main-moved"], "{result}");
                        works.git(name, &["fetch", "-q", "origin"]);
                        works.git(name, &["merge", "-q", "-S", "--no-edit", "origin/main"]);
                    }
                    panic!("{name} never got through");
                });
            }
        });
        let audit = works.claim("bob", &["audit", "--json"]);
        audit.assert_code(0);
        let audit = audit.json();
        let entries = audit["integrated"].as_array().unwrap();
        assert_eq!(entries.len(), 2, "{audit:#}");
        assert!(entries.iter().all(|entry| entry["attested"] == true));
    }
}
