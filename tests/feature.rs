mod common;

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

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

// [test:core/fr-017#1]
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

// [test:core/fr-018#1]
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

// [test:core/fr-019#1]
#[test]
fn cyrillic_descriptions_work_without_a_short_name() {
    let dir = project();
    let report = run(dir.path(), &["feature", "new", "Добавить вход по паролю"]);
    assert_eq!(report["group"], "vkhod-parolyu");
    let spec = fs::read_to_string(dir.path().join("specs/001-vkhod-parolyu/spec.md")).unwrap();
    assert!(spec.starts_with("# Feature Specification: Добавить вход по паролю\n"));
    assert_eq!(common::items(dir.path()).len(), 3);

    let report = run(dir.path(), &["feature", "new", "Ґанок і її під'їзд"]);
    assert_eq!(report["group"], "ganok-yiyi-pidyizd");
}

// [test:core/fr-021#1]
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

// [test:core/fr-022#1]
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
    write(
        "spec.md",
        "# Login\nReport a `[NEEDS CLARIFICATION: x]` marker.\n<!-- [NEEDS CLARIFICATION: y] -->\n",
    );
    assert_eq!(step(), "plan");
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

// [test:core/fr-024#1]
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

// [test:core/fr-020#1]
#[test]
fn parallel_calls_share_neither_number_nor_group() {
    for _ in 0..5 {
        let dir = project();
        // the first two differ in name but not in their group, `f-2fa`
        let names = ["2fa", "f-2fa", "a", "b", "c", "d"];
        let children = names.map(|name| {
            Command::new(env!("CARGO_BIN_EXE_specknit"))
                .args(["feature", "new", "Something", "--short-name", name])
                .current_dir(dir.path())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap()
        });
        let succeeded = children.map(|mut child| child.wait().unwrap().success());
        assert!(succeeded[0] != succeeded[1], "{succeeded:?}");
        assert!(succeeded[2..].iter().all(|ok| *ok), "{succeeded:?}");

        let mut features: Vec<String> = fs::read_dir(dir.path().join("specs"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        features.sort();
        let numbers: Vec<&str> = features.iter().map(|name| &name[..3]).collect();
        assert_eq!(numbers, ["001", "002", "003", "004", "005"]);
        let active = run(dir.path(), &["feature", "status"]);
        assert_eq!(active["feature"], features[4].as_str());
    }
}

fn activate(dir: &Path, feature_directory: &str) {
    let json = json!({ "feature_directory": feature_directory });
    fs::write(dir.join(".specify/feature.json"), json.to_string()).unwrap();
}

// [test:core/fr-023#1]
#[test]
fn the_active_feature_cannot_be_outside_specs() {
    let parent = tempfile::tempdir().unwrap();
    let outside = parent.path().join("001-other");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("spec.md"), "# Other\n").unwrap();
    let root = parent.path().join("project");
    fs::create_dir(&root).unwrap();
    assert_eq!(code(&specknit(&root, &["init"])), 0);
    run(&root, &["feature", "new", "Login"]);

    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut values = vec![
        "../001-other".to_string(),
        "specs/../../001-other".to_string(),
        "../missing".to_string(),
        outside.to_str().unwrap().to_string(),
        "specs".to_string(),
        ".".to_string(),
    ];
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&outside, root.join("specs/002-link")).unwrap();
        values.push("specs/002-link".to_string());
    }
    for value in values {
        activate(&root, &value);
        let message = refused(&root, &["plan", "setup"]);
        assert!(message.contains("not a directory in specs/"), "{message}");
    }
    assert!(!outside.join("plan.md").exists());
}

#[test]
fn the_active_feature_may_be_spelled_in_other_ways() {
    let dir = project();
    let expected = run(dir.path(), &["feature", "new", "Login"]);
    let absolute = dir.path().join("specs/001-login");
    for value in [
        "specs/001-login/",
        "./specs/x/../001-login",
        absolute.to_str().unwrap(),
    ] {
        fs::create_dir_all(dir.path().join("specs/x")).unwrap();
        activate(dir.path(), value);
        assert_eq!(run(dir.path(), &["feature", "status"]), expected, "{value}");
    }
}
