//! `[coordination]` and `specknit claim`: how claimed work gets to the main branch.

mod common;

use serde_json::Value;

use common::Sandbox;
use common::example::{commit, git};

const ALICE: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIMWlTQee5ovcYMOK5D";
const CI: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOther5ovcYMOK5DQQ";

#[track_caller]
fn assert_refused(settings: &str, message: &str) {
    let project = Sandbox::new();
    project.write("specknit.toml", settings);
    let result = project.run(&["lint"]);
    result.assert_code(2);
    assert!(result.stderr().contains(message), "{settings}\n{result}");
}

// [test:integration/fr-001#1]
mod the_verifiers {
    use super::*;

    #[test]
    fn are_nobody_who_does_the_work() {
        let lists = |verifier: &str, key: &str| {
            format!(
                "[coordination.members]\nalice = [{ALICE:?}]\n[coordination.verifiers]\n{verifier} = [{key:?}]\n"
            )
        };
        assert_refused(&lists("ci", ALICE), "a key that alice has already");
        // The comment is no part of the key.
        let renamed = format!("{ALICE} ci@example.com");
        assert_refused(&lists("ci", &renamed), "a key that alice has already");
        assert_refused(&lists("alice", CI), "alice is in coordination.members and");

        let project = Sandbox::new();
        project.write("specknit.toml", lists("ci", CI));
        let settings = &project.run(&["check", "--json"]).json()["config"]["coordination"];
        assert_eq!(settings["verifiers"]["ci"][0], CI, "{settings:#}");
        assert_eq!(settings["members"]["alice"][0], ALICE);
    }

    #[test]
    fn have_names_and_keys_like_members() {
        let list = |entry: &str| format!("[coordination.verifiers]\n{entry}\n");
        assert_refused(&list("ci = []"), "coordination.verifiers.ci has no key");
        assert_refused(&list("ci = [\"AAAA\"]"), "public SSH key");
        assert_refused(&list(&format!("\"c,*\" = [{CI:?}]")), "invalid name");
    }
}

// [test:integration/fr-002#1]
#[test]
fn a_level_needs_somebody_who_can_reach_it() {
    let level = |level: &str| format!("[coordination]\nminimum_enforcement = {level:?}\n");
    let verifiers = format!("[coordination.verifiers]\nci = [{CI:?}]\n");
    for name in ["checked", "enforced"] {
        assert_refused(&level(name), "needs [coordination.verifiers]");
        let project = Sandbox::new();
        project.write("specknit.toml", level(name) + &verifiers);
        let settings = &project.run(&["check", "--json"]).json()["config"]["coordination"];
        assert_eq!(settings["minimum_enforcement"], name);
        assert_eq!(settings["enforced_by"], "hook");
    }
    assert_refused(&(level("strict") + &verifiers), "advisory");
    assert_refused("[coordination]\nenforced_by = \"trust\"\n", "forge");
    // The default needs nobody.
    let project = Sandbox::new();
    project.write("specknit.toml", level("advisory"));
    let result = project.run(&["check"]);
    assert!(!result.stderr().contains("coordination"), "{result}");
}

// [test:integration/fr-003#1]
#[test]
fn weaker_settings_are_shown() {
    let strict = format!(
        "[coordination]\nminimum_enforcement = \"enforced\"\n[coordination.verifiers]\nci = [{CI:?}]\n"
    );
    let weak = format!(
        "[coordination]\nminimum_enforcement = \"checked\"\nenforced_by = \"forge\"\n\
         [coordination.verifiers]\nci = [{CI:?}]\nbot = [{ALICE:?}]\n"
    );
    let codes = |before: &str, after: &str, direction: &str| -> Vec<String> {
        let project = Sandbox::new();
        project.write("specknit.toml", before);
        project.write(".specify/memory/constitution.md", "# Rules\n");
        git(&project, &["init", "--quiet"]);
        commit(&project);
        project.write("specknit.toml", after);
        let result = project.run(&["policy", "diff", "--base", "HEAD", "--json"]);
        let result = result.json();
        let changes = result[direction].as_array().unwrap().iter();
        let code = |change: &Value| change["code"].as_str().unwrap().to_string();
        changes.map(code).collect()
    };
    let expected = [
        "coordination.enforced_by",
        "coordination.minimum_enforcement",
        "coordination.verifiers",
    ];
    for (before, after, direction) in [
        (&strict, &weak, "weakened"),
        (&weak, &strict, "strengthened"),
    ] {
        let mut found = codes(before, after, direction);
        found.sort();
        found.dedup();
        assert_eq!(found, expected, "{direction}");
    }
}
