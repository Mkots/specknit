//! The skill `specknit-discover`: its text, and the commands that it uses.

mod common;

use common::example::{commit, edit, git};
use common::{Sandbox, field};
use serde_json::{Value, json};
use specknit::testing::scaffold::agent;

fn skill(name: &str) -> &'static str {
    let path = format!(".claude/skills/specknit-{name}/SKILL.md");
    let mut files = agent("claude").unwrap().files().iter();
    files.find(|file| file.path == path).unwrap().content
}

/// The project for the cases, committed as `main`.
fn project() -> Sandbox {
    let project = Sandbox::copy_of("tests/fixtures/discover/project");
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);
    project
}

#[track_caller]
fn json(project: &Sandbox, args: &[&str]) -> Value {
    project.run(args).assert_code(0).json()
}

// [test:discover/fr-001#1]
#[test]
fn the_skill_is_installed_and_needs_no_feature() {
    let project = Sandbox::initialized();
    let installed = project.read(".claude/skills/specknit-discover/SKILL.md");
    assert_eq!(installed, skill("discover"));
    for part in [
        "--path <path>",
        "--base <revision>",
        "It needs no active feature",
        "leaves `.specify/feature.json` alone",
    ] {
        assert!(installed.contains(part), "{part}");
    }
    // These would ask for an active feature.
    for command in ["feature status", "feature new", "setup"] {
        assert!(
            !installed.contains(&format!("specknit {command}")),
            "{command}"
        );
    }
}

// [test:discover/fr-002#1]
mod the_evidence {
    use super::*;

    const LEFT_OUT: [&str; 3] = ["--include-unsupported", "--show-ignored", "--json"];

    #[test]
    fn tells_the_files_of_a_directory_apart() {
        let project = project();
        let command = ["untraced", "--path", "src/auth/"];
        let text = "specknit untraced --path <path> --include-unsupported --show-ignored --json";
        assert!(skill("discover").contains(text));
        let report = json(&project, &[&command[..], &LEFT_OUT].concat());
        let gaps = [
            json!({"file": "src/auth/format.ts", "kind": "untagged", "tags": []}),
            json!({"file": "src/auth/google.ts", "kind": "untagged", "tags": []}),
            json!({"file": "src/auth/password.ts", "kind": "unlinked",
                   "tags": [{"id": "impl:auth/fr-020#1", "line": 1}]}),
        ];
        assert_eq!(report["gaps"], json!(gaps));
        assert_eq!(
            field(&report["ignored"], "path"),
            ["src/auth/client.generated.ts"]
        );
        assert_eq!(
            field(&report["unsupported"], "path"),
            ["src/auth/settings.json"]
        );

        let linked = json(
            &project,
            &["query", "--json", "--file", "src/auth/session.ts"],
        );
        assert_eq!(field(&linked["requirements"], "id"), ["req:auth/fr-001#2"]);
    }

    /// `untraced --base` would leave out the file without a tag.
    #[test]
    fn of_a_branch_includes_files_that_never_had_a_link() {
        let project = project();
        git(&project, &["switch", "--quiet", "--create", "work"]);
        edit(
            &project,
            "src/auth/google.ts",
            "unknown account",
            "no account",
        );
        std::fs::remove_file(project.path().join("src/register.ts")).unwrap();

        let impact = json(&project, &["impact", "--base", "main", "--json"]);
        let changed = &impact["comparison"]["changed_files"];
        let expected = json!({"src/auth/google.ts": "modified", "src/register.ts": "deleted"});
        assert_eq!(changed, &expected);
        assert_eq!(
            field(&impact["changed"], "id"),
            ["req:registration/fr-001#1"]
        );

        let since = json(&project, &["untraced", "--base", "main", "--json"]);
        assert_eq!(since["gaps"], json!([]));
        let command = ["untraced", "--path", "src/auth/google.ts"];
        let report = json(&project, &[&command[..], &LEFT_OUT].concat());
        assert_eq!(field(&report["gaps"], "kind"), ["untagged"]);
    }

    #[test]
    fn changes_nothing() {
        let project = project();
        for args in [
            &["untraced", "--path", "src"][..],
            &["impact", "--base", "main"],
            &["impact", "--requirement", "auth/fr-001"],
            &["query", "auth/fr-001"],
        ] {
            project.run(args).assert_code(0);
        }
        let status = git(&project, &["status", "--porcelain", "--ignored"]);
        assert_eq!(status.stdout(), "");
        let active = project.run(&["feature", "status", "--json"]).json();
        assert_eq!(active["group"], "registration");
    }
}

// [test:discover/fr-003#1]
#[test]
fn the_recommendation_is_one_of_seven_with_its_evidence() {
    let skill = skill("discover");
    for outcome in [
        "**Reuse** a requirement",
        "**Revise** a requirement",
        "**Add** a requirement",
        "**Split** the work",
        "**New feature**",
        "**No link needed**",
        "**Inconclusive**",
    ] {
        assert!(skill.contains(&format!("| {outcome}")), "{outcome}");
    }
    for rule in [
        "**Confirmed**",
        "**Inferred**",
        "is **not** evidence",
        "contradict each other, show both",
        "If an open question would change the outcome, put it first",
        "with its revision, the place is `file:line`",
    ] {
        assert!(skill.contains(rule), "{rule}");
    }
}

// [test:discover/fr-004#1]
#[test]
fn the_skill_writes_nothing_and_the_convergence_refers_to_it() {
    let skill = skill("discover");
    assert!(skill.contains("This skill is **read-only**"));
    assert!(skill.contains("no specification, tag, task or line in `.specknitignore`"));
    assert!(skill.contains("Do not take the next step yourself"));
    // Without the feature, the next skill would work on the active one.
    for next in ["clarify", "converge"] {
        let command = format!("`/specknit-{next} --feature <feature>");
        assert!(skill.contains(&command), "{command}");
    }
    assert!(self::skill("converge").contains("`/specknit-discover --path <file>`"));
}
