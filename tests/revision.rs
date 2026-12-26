//! `specknit revision`: texts that changed while the revision stayed the same.

mod common;

use common::example::{commit, edit, git};
use common::shop::*;
use common::{CliResult, Sandbox, field, tag};
use serde_json::{Value, json};

const HELP: &str = "req:shop/fr-003#1";
const RECORDS: &str = "specs/001-shop/editorial.json";
const OLD: &str = "The shop MUST explain the refund.";
const NEW: &str = "The shop MUST explain the refund and the card.";

/// The shop with these settings, committed as `main`, on a branch.
fn committed(config: &str) -> Sandbox {
    let project = shop();
    project.write("specknit.toml", config);
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);
    git(&project, &["switch", "--quiet", "--create", "work"]);
    project
}

fn changed(config: &str) -> Sandbox {
    let project = committed(config);
    edit(&project, SPEC, OLD, NEW);
    results(&project, "passed", "passed");
    project
}

#[track_caller]
fn check(project: &Sandbox, code: i32) -> Value {
    let result = project.run(&["revision", "check", "--base", "main", "--json"]);
    result.assert_code(code).json()
}

/// What a person does who says yes on the terminal.
#[track_caller]
fn confirm(project: &Sandbox, answer: &str) -> CliResult {
    let binary = env!("CARGO_BIN_EXE_specknit");
    let command = format!("'{binary}' revision confirm shop/fr-003 --base main");
    let line = format!("printf '{answer}\\n' | script -qec \"{command}\" /dev/null");
    project.run_program("sh", &["-c", &line])
}

// [test:revision/fr-001#2]
#[test]
fn only_a_text_that_something_was_made_for_counts() {
    let project = committed("");
    assert_eq!(check(&project, 0)["unraised"], json!([]));

    // line breaks and another file are no change
    edit(&project, SPEC, OLD, "The shop MUST\nexplain   the refund.");
    check(&project, 0);

    edit(&project, SPEC, "#### FR-003: Help", "#### FR-003: Advice");
    assert_eq!(field(&check(&project, 1)["unraised"], "id"), [HELP]);

    // a draft, to which nothing was or is linked
    let project = committed("");
    project.write(
        "docs/more.md",
        "# More\n\n`req:more#1`\n\nText.\n\nNeeds: impl\n",
    );
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    edit(&project, "docs/more.md", "Text.", "Another text.");
    assert_eq!(check(&project, 0)["unraised"], json!([]));
    // its first code is for a text that nobody agreed on
    project.write("web/more.ts", tag("impl:more#1") + "export {};\n");
    assert_eq!(field(&check(&project, 1)["unraised"], "id"), ["req:more#1"]);
    edit(&project, "docs/more.md", "req:more#1", "req:more#2");
    edit(&project, "web/more.ts", "impl:more#1", "impl:more#2");
    check(&project, 0);
    edit(&project, "docs/more.md", "req:more#2", "req:more#1");
    edit(&project, "web/more.ts", "impl:more#2", "impl:more#1");
    // a new requirement with its code has no earlier text
    let new = "# New\n\n`req:new#1`\n\nText.\n\nNeeds: impl\n";
    project.write("docs/new.md", new);
    project.write("web/new.ts", tag("impl:new#1") + "export {};\n");
    assert_eq!(field(&check(&project, 1)["unraised"], "id"), ["req:more#1"]);
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    edit(&project, "docs/more.md", "Another text.", "A third text.");
    assert_eq!(field(&check(&project, 1)["unraised"], "id"), ["req:more#1"]);
    edit(&project, "docs/more.md", "req:more#1", "req:more#2");
    check(&project, 0);
}

// [test:revision/fr-002#1]
#[test]
fn check_shows_what_changed() {
    let project = changed("");
    let report = check(&project, 1);
    assert_eq!(report["ok"], false);
    let change = &report["unraised"][0];
    assert_eq!(change["id"], HELP);
    assert_eq!(
        (&change["file"], &change["line"]),
        (&json!(SPEC), &json!(21))
    );
    assert_eq!(
        change["diff"],
        json!([format!("- {OLD}"), format!("+ {NEW}")])
    );
    let text = project.run(&["revision", "check", "--base", "main"]);
    let expected = format!("{HELP}  {SPEC}:21\n    - {OLD}\n    + {NEW}\n");
    assert!(text.assert_code(1).stdout().contains(&expected), "{text}");

    let result = project.run(&["revision", "check", "--base", "nothing"]);
    result.assert_code(2);
}

// [test:revision/fr-003#1]
mod the_gate {
    use super::*;

    const RULE: &str = "[policy]\nrequire_revision_on_change = true\n";

    #[track_caller]
    fn compared(project: &Sandbox, option: &str, code: i32) -> Value {
        let result = project.run(&["gate", "--json", option, "main"]);
        result.assert_code(code).json()
    }

    #[test]
    fn fails_with_both_texts() {
        let project = changed(RULE);
        for option in ["--base", "--revision-base"] {
            let report = compared(&project, option, 1);
            assert_eq!(codes(&report), ["revision.unchanged"], "{option}");
            let found = finding(&report, "revision.unchanged");
            assert_eq!(found["requirement"], HELP);
            assert_eq!(found["notes"][0], format!("- {OLD}"));
            assert_eq!(found["notes"][1], format!("+ {NEW}"));
            assert_eq!(states(&report, HELP)[0], "fail:text_changed");
            assert_eq!(report["revision_base"], "main");
        }
        // everything is evaluated
        let report = compared(&project, "--revision-base", 1);
        assert_eq!(report["scope"]["requested"], "full");
        assert_eq!(report["summary"]["evaluated"], 3);

        edit(&project, SPEC, HELP, "req:shop/fr-003#2");
        let report = compared(&project, "--revision-base", 1);
        assert!(!codes(&report).contains(&"revision.unchanged"));
        edit(
            &project,
            "web/shop.ts",
            "impl:shop/fr-003#1",
            "impl:shop/fr-003#2",
        );
        results(&project, "passed", "passed");
        compared(&project, "--revision-base", 0);
    }

    #[test]
    fn fails_for_an_open_requirement_with_its_first_code() {
        let project = committed(RULE);
        let open = "# More\n\n`req:more#1`\n\nAt least 8.\n\nNeeds: impl\n";
        project.write("docs/more.md", open);
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        edit(&project, "docs/more.md", "At least 8", "At least 12");
        project.write("web/more.ts", tag("impl:more#1") + "export {};\n");
        results(&project, "passed", "passed");
        for option in ["--base", "--revision-base"] {
            let report = compared(&project, option, 1);
            assert_eq!(codes(&report), ["revision.unchanged"], "{option}");
        }
        // a person can confirm it like any other one
        let binary = env!("CARGO_BIN_EXE_specknit");
        let command = format!("'{binary}' revision confirm more --base main");
        let line = format!("echo yes | script -qec \"{command}\" /dev/null");
        project.run_program("sh", &["-c", &line]).assert_code(0);
        compared(&project, "--revision-base", 0);
    }

    #[test]
    fn needs_something_to_compare_with() {
        let project = changed(RULE);
        let result = project.run(&["--profile", "ci", "gate", "--json"]);
        let report = result.assert_code(2).json();
        assert_eq!(codes(&report), ["revision.no_base"]);
        assert_eq!(finding(&report, "revision.no_base")["kind"], "error");
        // Only a check that others rely on has to be complete.
        let result = project.run(&["gate"]);
        let text = result.assert_code(0).stdout();
        assert!(
            text.contains("\nChanged texts were not looked for"),
            "{result}"
        );
        let report = compared(&project, "--revision-base", 1);
        assert_eq!(codes(&report), ["revision.unchanged"]);
        let result = project.run(&["gate", "--json", "--revision-base", "nothing"]);
        let report = result.assert_code(2).json();
        assert_eq!(codes(&report), ["revision.unusable"]);
    }

    #[test]
    fn only_warns_by_default() {
        let project = changed("");
        let report = compared(&project, "--revision-base", 0);
        let warnings = field(&report["warnings"], "code");
        assert!(warnings.contains(&"revision.unchanged"), "{warnings:?}");
        assert!(gate(&project, 0)["revision_base"].is_null());
        let text = project.run(&["gate"]);
        let line = "\nChanged texts were not looked for, because there is no --revision-base\n";
        assert!(text.stdout().contains(line), "{text}");
        project.write(
            "specknit.toml",
            "[policy]\nrequire_revision_on_change = false\n",
        );
        let text = project.run(&["gate"]);
        assert!(!text.stdout().contains(line), "{text}");
    }
}

// [test:revision/fr-004#1]
#[test]
fn bump_changes_the_document_and_shows_what_has_to_follow() {
    let project = shop();
    let tasks = "specs/001-shop/tasks.md";
    project.write(
        tasks,
        "# Tasks\n\n- [x] T001 Help (`req:shop/fr-003#1`)\n- [x] T002 Other (`req:shop/fr-003#10`)\n",
    );
    project.write(
        "docs/more.md",
        "# More\n\n`req:more#1`\n\nText.\n\nNeeds: req:shop/fr-003#1, req:shop/fr-002#*\n",
    );
    let before = [SPEC, "web/shop.ts", TESTS, tasks, "docs/more.md"].map(|file| project.read(file));
    let result = project.run(&["revision", "bump", "shop/fr-003", "--json"]);
    let report = result.assert_code(0).json();
    assert_eq!(report["before"], HELP);
    assert_eq!(report["after"], "req:shop/fr-003#2");
    assert_eq!(
        project.read(SPEC),
        before[0].replace("`req:shop/fr-003#1`", "`req:shop/fr-003#2`")
    );
    for (file, before) in ["web/shop.ts", TESTS, tasks, "docs/more.md"]
        .iter()
        .zip(&before[1..])
    {
        assert_eq!(project.read(file), *before);
    }
    assert_eq!(field(&report["outdated"], "id"), ["impl:shop/fr-003#1"]);
    assert_eq!(field(&report["references"], "from"), ["req:more#1"]);
    assert_eq!(
        report["mentions"],
        json!([
            {"file": "docs/more.md", "line": 7},
            {"file": tasks, "line": 3},
        ])
    );
    let text = project.run(&["revision", "bump", "req:shop/fr-003#2"]);
    let text = text.assert_code(0).stdout();
    assert!(
        text.starts_with("req:shop/fr-003#2 -> req:shop/fr-003#3  "),
        "{text}"
    );
    assert!(text.contains("impl:shop/fr-003#1  web/shop.ts:5"), "{text}");

    for (id, reason) in [
        ("shop/fr-009", "does not exist"),
        ("shop/fr-003#1", "it is req:shop/fr-003#3"),
    ] {
        let result = project.run(&["revision", "bump", id]);
        let message = result.assert_code(2).stderr();
        assert!(message.contains(reason), "{message}");
    }
    project.write("docs/again.md", "# Again\n\n`req:shop/fr-001#1`\n\nText.\n");
    let spec = project.read(SPEC);
    let result = project.run(&["revision", "bump", "shop/fr-001"]);
    let message = result.assert_code(2).stderr();
    assert!(message.contains("is defined twice"), "{message}");
    assert_eq!(project.read(SPEC), spec);
}

// [test:revision/fr-005#1]
#[test]
fn only_a_person_confirms() {
    let project = changed("");
    let recorded = || project.path().join(RECORDS).exists();
    let args = ["revision", "confirm", "shop/fr-003", "--base", "main"];
    let binary = env!("CARGO_BIN_EXE_specknit");
    // `setsid` takes the terminal away, if the tests have one
    let result = project.run_program("setsid", &[&["--wait", binary], &args[..]].concat());
    let message = result.assert_code(2).stderr();
    assert!(message.contains("a person has to run"), "{result}");
    let preview = project.run(&[&args[..], &["--preview"]].concat());
    let text = preview.assert_code(0).stdout();
    assert!(text.contains(OLD) && text.contains(NEW), "{text}");
    confirm(&project, "no").assert_code(2);
    assert!(!recorded());

    let result = confirm(&project, "yes");
    assert!(result.assert_code(0).stdout().contains(NEW), "{result}");
    assert!(recorded());
    let report = check(&project, 0);
    assert_eq!(field(&report["confirmed"], "id"), [HELP]);
    let again = project.run(&args);
    assert!(
        again.assert_code(2).stderr().contains("confirmed already"),
        "{again}"
    );
}

// [test:revision/fr-006#1]
#[test]
fn a_confirmation_is_for_exactly_this_change() {
    let project = changed("");
    confirm(&project, "yes").assert_code(0);
    // the same words
    edit(
        &project,
        SPEC,
        NEW,
        &NEW.replace("the refund", "the\nrefund"),
    );
    check(&project, 0);
    edit(&project, SPEC, "and the card", "and the bank");
    assert_eq!(field(&check(&project, 1)["unraised"], "id"), [HELP]);

    // the next one starts at the confirmed text
    edit(&project, SPEC, "and the bank", "and the card");
    commit(&project);
    git(&project, &["tag", "confirmed"]);
    edit(&project, SPEC, "and the card", "and each card");
    let binary = env!("CARGO_BIN_EXE_specknit");
    let command = format!("'{binary}' revision confirm shop/fr-003 --base confirmed");
    let line = format!("echo yes | script -qec \"{command}\" /dev/null");
    project.run_program("sh", &["-c", &line]).assert_code(0);
    // both together lead from the text on main to this one
    check(&project, 0);
    // another revision has no confirmation
    let records = project.read(RECORDS);
    project.write(RECORDS, records.replace("fr-003#1", "fr-003#2"));
    check(&project, 1);

    for broken in ["{", "{\"version\": 7}"] {
        project.write(RECORDS, broken);
        let result = project.run(&["revision", "check", "--base", "main"]);
        let message = result.assert_code(2).stderr();
        assert!(message.contains(RECORDS), "{message}");
    }
}
