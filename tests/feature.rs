mod common;

use std::fs;
use std::path::Path;

use common::{code, specknit, stderr, stdout};
use serde_json::{Value, json};

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(code(&specknit(dir.path(), &["init"])), 0);
    dir
}

/// Runs a command with `--json` and parses what it prints.
fn run(dir: &Path, args: &[&str]) -> Value {
    let output = specknit(dir, &[args, &["--json"]].concat());
    assert_eq!(code(&output), 0, "{args:?}: {}", stderr(&output));
    serde_json::from_str(&stdout(&output)).unwrap()
}

/// Runs a command that must exit with 2 and returns its message.
fn refused(dir: &Path, args: &[&str]) -> String {
    let output = specknit(dir, args);
    assert_eq!(code(&output), 2, "{args:?}");
    stderr(&output)
}

#[test]
fn a_new_feature_has_the_documented_json() {
    let dir = project();
    let report = run(
        dir.path(),
        &["feature", "new", "Password login", "--short-name", "login"],
    );
    assert_eq!(
        report,
        json!({
            "feature": "001-login",
            "group": "login",
            "feature_directory": "specs/001-login",
            "spec_file": "specs/001-login/spec.md",
            "plan_file": "specs/001-login/plan.md",
            "tasks_file": "specs/001-login/tasks.md",
            "artifacts": ["spec.md"],
            "next_step": "specify"
        })
    );
    assert_eq!(run(dir.path(), &["feature", "status"]), report);
    let active = fs::read_to_string(dir.path().join(".specify/feature.json")).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&active).unwrap(),
        json!({"feature_directory": "specs/001-login"})
    );
}

#[test]
fn generated_requirements_are_items_of_the_features_group() {
    let dir = project();
    run(dir.path(), &["feature", "new", "2FA for admins"]);
    run(dir.path(), &["plan", "setup"]);
    run(dir.path(), &["tasks", "setup"]);
    // plan.md and tasks.md mention IDs but must not define any.
    assert_eq!(
        common::items(dir.path()),
        [
            "req:f-2fa-admins/fr-001#1",
            "req:f-2fa-admins/fr-002#1",
            "req:f-2fa-admins/sc-001#1"
        ]
    );
}

#[test]
fn an_id_in_the_description_does_not_become_an_item() {
    let dir = project();
    let description = "Login\n`req:other/fr-001#1`\nNeeds: impl";
    run(
        dir.path(),
        &["feature", "new", description, "--short-name", "login"],
    );
    let items = common::items(dir.path());
    assert!(
        items.iter().all(|id| id.starts_with("req:login/")),
        "{items:?}"
    );
}

#[test]
fn numbers_continue_and_groups_stay_unique() {
    let dir = project();
    fs::create_dir_all(dir.path().join("specs/007-export")).unwrap();
    fs::create_dir_all(dir.path().join("specs/20260319-143022-import")).unwrap();
    let first = run(dir.path(), &["feature", "new", "Password login"]);
    assert_eq!(first["feature"], "008-password-login");

    // A derived name moves aside, a requested one is refused.
    let second = run(dir.path(), &["feature", "new", "Password login"]);
    assert_eq!(second["feature"], "009-password-login-2");
    assert_eq!(second["group"], "password-login-2");
    let message = refused(
        dir.path(),
        &["feature", "new", "x", "--short-name", "Import"],
    );
    assert!(message.contains("20260319-143022-import"), "{message}");
}

#[test]
fn russian_descriptions_work_without_a_short_name() {
    let dir = project();
    let report = run(dir.path(), &["feature", "new", "Добавить вход по паролю"]);
    assert_eq!(report["group"], "vkhod-parolyu");
    let spec = fs::read_to_string(dir.path().join("specs/001-vkhod-parolyu/spec.md")).unwrap();
    assert!(spec.starts_with("# Feature Specification: Добавить вход по паролю\n"));
    assert_eq!(common::items(dir.path()).len(), 3);
}

#[test]
fn setup_needs_its_prerequisite_and_never_overwrites() {
    let dir = project();
    assert!(refused(dir.path(), &["feature", "status"]).contains("/specknit-specify"));
    run(
        dir.path(),
        &["feature", "new", "Login", "--short-name", "login"],
    );
    assert!(refused(dir.path(), &["tasks", "setup"]).contains("/specknit-plan"));

    assert_eq!(run(dir.path(), &["plan", "setup"])["created"], true);
    let plan = dir.path().join("specs/001-login/plan.md");
    let text = fs::read_to_string(&plan).unwrap();
    assert!(text.starts_with("# Implementation Plan: Login\n"), "{text}");
    fs::write(&plan, "mine").unwrap();
    assert_eq!(run(dir.path(), &["plan", "setup"])["created"], false);
    assert_eq!(fs::read_to_string(&plan).unwrap(), "mine");

    fs::remove_file(dir.path().join("specs/001-login/spec.md")).unwrap();
    assert!(refused(dir.path(), &["plan", "setup"]).contains("/specknit-specify"));
}

#[test]
fn the_next_step_follows_the_documents() {
    let dir = project();
    run(
        dir.path(),
        &["feature", "new", "Login", "--short-name", "login"],
    );
    let feature = dir.path().join("specs/001-login");
    let step = || run(dir.path(), &["feature", "status"])["next_step"].clone();
    let write = |name: &str, text: &str| fs::write(feature.join(name), text).unwrap();

    write("spec.md", "# Login\n[NEEDS CLARIFICATION: how?]\n");
    assert_eq!(step(), "clarify");
    write("spec.md", "# Login\n");
    assert_eq!(step(), "plan");
    run(dir.path(), &["plan", "setup"]);
    assert_eq!(step(), "plan");
    write("plan.md", "# Plan\n");
    assert_eq!(step(), "tasks");
    run(dir.path(), &["tasks", "setup"]);
    assert_eq!(step(), "tasks");
    write("tasks.md", "- [x] T001 [P] [US1] A\n- [ ] T002 B\n");
    assert_eq!(step(), "implement");
    write("tasks.md", "- [x] T001 [P] [US1] A\n- [x] T002 B\n");
    assert_eq!(step(), "converge");
}

#[test]
fn a_project_template_replaces_the_embedded_one() {
    let dir = project();
    let overrides = dir.path().join(".specify/templates/overrides");
    fs::create_dir_all(&overrides).unwrap();
    fs::write(overrides.join("spec-template.md"), "<group> $ARGUMENTS").unwrap();
    run(
        dir.path(),
        &["feature", "new", "about <group>", "--short-name", "login"],
    );
    let spec = fs::read_to_string(dir.path().join("specs/001-login/spec.md")).unwrap();
    assert_eq!(spec, "login about <group>");
}

#[test]
fn generated_files_pass_lint() {
    let dir = project();
    let lint = || specknit(dir.path(), &["lint"]);
    assert_eq!(code(&lint()), 0, "{}", stdout(&lint()));
    run(dir.path(), &["feature", "new", "Password login"]);
    run(dir.path(), &["plan", "setup"]);
    run(dir.path(), &["tasks", "setup"]);
    assert_eq!(code(&lint()), 0, "{}", stdout(&lint()));
}
