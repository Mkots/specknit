//! `specknit review`: requirements that changed since a Git revision.

mod common;

use common::Sandbox;
use common::example::{commit, edit, example, git, repository};
use serde_json::{Value, json};

const SPEC: &str = "specs/001-greeting/spec.md";
const DROPPED: &str = "Spaces around the name are dropped.";
const PRESERVED: &str = "Spaces around the name are preserved.";

#[track_caller]
fn review(project: &Sandbox) -> Value {
    let result = project.run(&["review", "--base", "main", "--json"]);
    result.assert_code(0).json()
}

/// IDs of a list of evidence, each with its state.
fn states(evidence: &Value) -> Vec<(String, String)> {
    let text = |value: &Value| value.as_str().unwrap().to_string();
    let evidence = evidence.as_array().unwrap().iter();
    evidence
        .map(|link| (text(&link["id"]), text(&link["state"])))
        .collect()
}

fn pair(id: &str, state: &str) -> (String, String) {
    (id.to_string(), state.to_string())
}

/// `[kind:rest]`, which written out would be an item of this repository.
fn tag(kind: &str, rest: &str) -> String {
    format!("[{kind}:{rest}]")
}

// [test:review/fr-001#1]
mod the_comparison {
    use super::*;

    #[test]
    fn starts_at_the_merge_base_and_ends_at_the_files() {
        let project = repository();
        edit(&project, SPEC, DROPPED, PRESERVED);
        commit(&project);
        // the other branch goes on, which is no change of this one
        git(&project, &["switch", "--quiet", "main"]);
        edit(&project, SPEC, "greet the world", "greet everybody");
        commit(&project);
        git(&project, &["switch", "--quiet", "work"]);
        project.write(
            "notes.md",
            "`req:greeting/fr-003#1`\n\nNot added to Git yet.\n",
        );
        project.write("packages/greeting/src/index.ts", "// not committed\n");
        project.write(".turbo/ignored.md", "`req:greeting/fr-004#1`\n");

        let report = review(&project);
        let changes = report["changes"].as_array().unwrap();
        let kinds: Vec<_> = changes.iter().map(|change| &change["kind"]).collect();
        assert_eq!(kinds, ["added", "edited", "evidence"], "{report:#}");
        assert_eq!(
            report["changed_files"],
            json!({
                "notes.md": "added",
                "packages/greeting/src/index.ts": "modified",
                "specs/001-greeting/spec.md": "modified",
            })
        );
    }

    #[test]
    fn says_how_to_fetch_a_missing_base() {
        let project = repository();
        let result = project.run(&["review"]);
        let message = result.assert_code(2).stderr();
        assert!(message.contains("git fetch origin main"), "{result}");
        let result = project.run(&["review", "--base=--all"]);
        assert!(result.assert_code(2).stderr().contains("--all"), "{result}");
    }

    #[test]
    fn says_how_to_complete_a_shallow_checkout() {
        let origin = repository();
        git(&origin, &["switch", "--quiet", "main"]);
        project_commit(&origin, "main.txt");
        git(&origin, &["switch", "--quiet", "work"]);
        project_commit(&origin, "work.txt");
        let clone = Sandbox::new();
        let url = format!("file://{}", origin.path().display());
        let args = [
            "clone",
            "--quiet",
            "--depth=1",
            "--no-single-branch",
            &url,
            ".",
        ];
        git(&clone, &args);
        let result = clone.run(&["review"]);
        let message = result.assert_code(2).stderr();
        assert!(message.contains("git fetch --unshallow"), "{result}");
    }

    #[track_caller]
    fn project_commit(project: &Sandbox, file: &str) {
        project.write(file, "");
        commit(project);
    }

    #[test]
    fn needs_a_repository() {
        let result = example().run(&["review"]);
        assert!(result.assert_code(2).stderr().contains("Git repository"));
    }
}

// [test:review/fr-002#1]
#[test]
fn the_old_side_is_read_like_the_new_one() {
    // a project below the root of the repository, which hides a part of it
    let project = Sandbox::new();
    project.write(".ignore", "drafts/\n");
    project.write("app/.specify/x", "");
    project.write("app/spec.md", "`req:app/a#1`\n\nA.\n");
    project.write("app/drafts/spec.md", "`req:app/draft#1`\n\nDraft.\n");
    project.write("other/spec.md", "`req:other/a#1`\n\nOther.\n");
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);
    project.write("app/drafts/spec.md", "`req:app/draft#1`\n\nChanged.\n");
    project.write("other/spec.md", "`req:other/a#1`\n\nChanged.\n");
    let status = git(&project, &["status", "--porcelain"]);

    let run = |dir: &str| {
        let result = project.run_in(dir, &["review", "--base", "main", "--json"]);
        result.assert_code(0).json()
    };
    let report = run("app");
    assert_eq!(report["changes"], json!([]));
    assert_eq!(
        report["changed_files"],
        json!({"drafts/spec.md": "modified"})
    );
    // the same in every directory, and nothing is written
    assert_eq!(run("app/.specify"), report);
    let after = git(&project, &["status", "--porcelain"]);
    assert_eq!(after.stdout(), status.stdout());
}

// [test:review/fr-003#2]
#[test]
fn evidence_is_found_through_design_items() {
    let project = repository();
    project.write(
        "specs/001-greeting/plan.md",
        "`dsn:greeting/shape#1`\n\nThe shape.\n\nNeeds: impl:greeting/fr-001#1, test:greeting/fr-001#1\n\n\
         `[req:greeting/fr-001#1 --> dsn:greeting/shape#1]`\n",
    );
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    // the forwarding is for the old revision, so it has no effect any more
    edit(
        &project,
        SPEC,
        "`req:greeting/fr-001#1`",
        "`req:greeting/fr-001#2`",
    );
    let report = review(&project);
    assert_eq!(
        states(&report["changes"][0]["evidence"]),
        [
            pair("impl:greeting/fr-001#1", "outdated"),
            pair("test:greeting/fr-001#1", "outdated"),
        ],
        "{report:#}"
    );
    assert_eq!(report["changes"][0]["removed_evidence"], json!([]));

    // a current forwarding counts, also after an old one that was kept
    let plan = "specs/001-greeting/plan.md";
    let text = project.read(plan) + "`[req:greeting/fr-001#2 --> dsn:greeting/shape#1]`\n";
    project.write(plan, text);
    let report = review(&project);
    let evidence = states(&report["changes"][0]["evidence"]);
    assert_eq!(evidence.len(), 2);
    assert!(
        evidence.iter().all(|(_, state)| state == "linked"),
        "{report:#}"
    );
}

// [test:review/fr-004#1]
mod a_change {
    use super::*;

    #[test]
    fn of_the_text_alone_is_shown_with_both_versions() {
        let project = repository();
        edit(&project, SPEC, DROPPED, PRESERVED);
        let report = review(&project);
        assert_eq!(report["summary"], json!({"edited": 1}));
        let change = &report["changes"][0];
        let statement = |side: &str| change[side]["statement"].as_str().unwrap().to_string();
        assert!(statement("before").ends_with(DROPPED));
        assert!(statement("after").ends_with(PRESERVED));
        assert_eq!(
            states(&change["evidence"]),
            [
                pair("impl:greeting/fr-001#1", "linked"),
                pair("test:greeting/fr-001#1", "linked"),
                pair("test:greeting/fr-001-page#1", "linked"),
            ]
        );
        // the verdict on the links stays what it was
        project
            .run(&["trace", "--feature", "greeting"])
            .assert_code(0);
    }

    #[test]
    fn of_the_text_after_the_first_paragraph_counts() {
        let project = repository();
        edit(
            &project,
            SPEC,
            DROPPED,
            "Spaces are dropped.\n\nTabs are kept.",
        );
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        edit(&project, SPEC, "Tabs are kept.", "Tabs are dropped.");
        assert_eq!(review(&project)["summary"], json!({"edited": 1}));
    }

    #[test]
    fn of_the_revision_makes_the_evidence_outdated() {
        let project = repository();
        edit(&project, SPEC, DROPPED, PRESERVED);
        edit(
            &project,
            SPEC,
            "`req:greeting/fr-001#1`",
            "`req:greeting/fr-001#2`",
        );
        let report = review(&project);
        assert_eq!(report["summary"], json!({"revised": 1}));
        let change = &report["changes"][0];
        let evidence = states(&change["evidence"]);
        assert_eq!(evidence.len(), 3);
        assert!(evidence.iter().all(|(_, state)| state == "outdated"));
        assert_eq!(change["removed_needs"], json!([]));
    }

    #[test]
    fn of_whitespace_or_the_file_is_none() {
        let project = repository();
        edit(&project, SPEC, ". Spaces around", ".\nSpaces  around");
        let text = project.read(SPEC);
        project.write("specs/001-greeting/moved.md", text.replace('\n', "\r\n"));
        project.write(SPEC, "Moved.\n");
        let report = review(&project);
        assert_eq!(report["changes"], json!([]));
    }

    #[test]
    fn of_a_moved_requirement_has_both_places() {
        let project = repository();
        edit(&project, SPEC, DROPPED, PRESERVED);
        let text = project.read(SPEC);
        project.write("specs/001-greeting/moved.md", text);
        project.write(SPEC, "Moved.\n");
        let change = &review(&project)["changes"][0];
        assert_eq!(change["before"]["file"], SPEC);
        assert_eq!(change["after"]["file"], "specs/001-greeting/moved.md");
    }

    #[test]
    fn can_be_a_new_or_a_removed_requirement() {
        let project = repository();
        edit(&project, SPEC, "greeting/fr-002#1", "greeting/fr-009#1");
        let report = review(&project);
        assert_eq!(report["summary"], json!({"added": 1, "removed": 1}));
        let removed = &report["changes"][0];
        assert_eq!(removed["after"], json!(null));
        assert_eq!(removed["evidence"][0]["state"], "unlinked");
    }
}

// [test:review/fr-005#1]
mod evidence {
    use super::*;

    #[test]
    fn that_is_no_longer_needed_or_gone_is_told_apart() {
        let project = repository();
        edit(
            &project,
            SPEC,
            "Needs: impl, test, test:greeting/fr-001-page",
            "Needs: impl, test",
        );
        let test = tag("test", "greeting/fr-002#1");
        edit(&project, "packages/greeting/src/index.test.ts", &test, "");
        let report = review(&project);
        assert_eq!(report["summary"], json!({"needs": 1, "evidence": 1}));
        let needs = &report["changes"][0];
        assert_eq!(needs["removed_needs"], json!(["test:greeting/fr-001-page"]));
        let unlinked = pair("test:greeting/fr-001-page#1", "unlinked");
        assert!(states(&needs["evidence"]).contains(&unlinked));
        let gone = &report["changes"][1]["removed_evidence"];
        assert_eq!(states(gone), [pair("test:greeting/fr-002#1", "removed")]);
        assert_eq!(gone[0]["file_changed"], true);
    }

    #[test]
    fn that_was_missing_before_is_not_blamed_on_the_change() {
        let project = repository();
        let test = tag("test", "greeting/fr-002#1");
        edit(&project, "packages/greeting/src/index.test.ts", &test, "");
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        edit(&project, SPEC, DROPPED, PRESERVED);
        assert_eq!(review(&project)["summary"], json!({"edited": 1}));
        project.run(&["trace"]).assert_code(1);
    }
}

// [test:review/fr-006#1]
#[test]
fn the_text_asks_for_a_decision() {
    let project = repository();
    edit(&project, SPEC, DROPPED, PRESERVED);
    edit(&project, SPEC, "test:greeting/fr-002-page", "impl");
    let result = project.run(&["review", "--base", "main"]);
    let text = result.assert_code(0).stdout();
    for part in [
        "req:greeting/fr-001#1 \"FR-001: Greet by name\": edited at the same revision",
        "    at specs/001-greeting/spec.md:7\n",
        &format!(
            "    before: The page MUST greet the visitor by the name in the query. {DROPPED}\n"
        ),
        &format!(
            "    after:  The page MUST greet the visitor by the name in the query. {PRESERVED}\n"
        ),
        "    • impl:greeting/fr-001#1  apps/web/src/index.ts:5  linked, file not changed\n",
        "Did the meaning change?",
        "    removed test needs: test:greeting/fr-002-page\n",
        "2 requirements to review.",
    ] {
        assert!(text.contains(part), "{part} missing\n{result}");
    }
}

// [test:review/fr-007#1]
#[test]
fn owners_are_named_if_the_project_wants_it() {
    let project = repository();
    project.write("CODEOWNERS", "/specs/ @product\n/apps/ @web\n");
    edit(&project, SPEC, DROPPED, PRESERVED);
    assert!(review(&project).get("owners").is_none());
    let config = "[reports.codeowners]\nenabled = true\nformat = \"github\"\n";
    project.write("specknit.toml", config);
    let owners = &review(&project)["owners"];
    assert_eq!(owners[SPEC]["entries"][0]["owners"], json!(["@product"]));
    let app = &owners["apps/web/src/index.ts"];
    assert_eq!(app["entries"][0]["owners"], json!(["@web"]));
}

// [test:review/fr-008#1]
#[test]
fn requirements_that_rely_on_a_changed_one_are_named() {
    let project = repository();
    project.write(
        "specs/002-mail/spec.md",
        "`req:mail/fr-001#1`\n\nMail.\n\nNeeds: req:greeting/fr-001#*, req:greeting/fr-002#1\n",
    );
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    edit(&project, SPEC, DROPPED, PRESERVED);
    let mail = "specs/002-mail/spec.md";
    edit(&project, mail, "fr-002#1", "fr-002#2");
    let report = review(&project);
    let changes = report["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 2, "{report:#}");
    let dependents = &changes[0]["dependents"];
    // the example's own dependency comes first
    assert_eq!(dependents[0]["from"], "req:escaping/fr-001#1");
    assert_eq!(dependents[1]["from"], "req:mail/fr-001#1");
    assert_eq!(dependents[1]["reference"], "req:greeting/fr-001#*");
    assert_eq!(dependents[1]["resolution"], "matched");
    // the code of the greeting is not that of the mail
    assert_eq!(changes[1]["evidence"], json!([]));
    assert_eq!(
        changes[1]["changed_needs"],
        json!([{"before": "req:greeting/fr-002#1", "after": "req:greeting/fr-002#2"}])
    );
    let result = project.run(&["review", "--base", "main"]);
    for part in [
        "← req:mail/fr-001#1 needs req:greeting/fr-001#*",
        "changed need: req:greeting/fr-002#1 -> req:greeting/fr-002#2",
    ] {
        assert!(
            result.stdout().contains(part),
            "{part} is missing\n{result}"
        );
    }

    // needs without a revision follow that of the requirement
    edit(
        &project,
        SPEC,
        "`req:greeting/fr-001#1`",
        "`req:greeting/fr-001#2`",
    );
    let report = review(&project);
    assert_eq!(report["changes"][0]["changed_needs"], json!([]));
}
