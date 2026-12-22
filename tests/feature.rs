mod common;

use std::fs;
use std::process::{Command, Stdio};

use common::Sandbox;
use serde_json::{Value, json};

// [test:core/fr-017#1]
#[test]
fn a_new_feature_has_the_documented_json() {
    let project = Sandbox::initialized();
    let report = project
        .run(&[
            "feature",
            "new",
            "Password login",
            "--short-name",
            "login",
            "--json",
        ])
        .assert_code(0)
        .json();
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
    assert_eq!(
        project
            .run(&["feature", "status", "--json"])
            .assert_code(0)
            .json(),
        report
    );
    let active = fs::read_to_string(project.path().join(".specify/feature.json")).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&active).unwrap(),
        json!({"feature_directory": "specs/001-login"})
    );
}

#[test]
fn generated_requirements_are_items_of_the_features_group() {
    let project = Sandbox::initialized();
    project
        .run(&["feature", "new", "2FA for admins"])
        .assert_code(0);
    project.run(&["plan", "setup"]).assert_code(0);
    project.run(&["tasks", "setup"]).assert_code(0);
    // plan.md and tasks.md mention IDs but must not define any.
    assert_eq!(
        common::items(project.path()),
        [
            "req:f-2fa-admins/fr-001#1",
            "req:f-2fa-admins/fr-002#1",
            "req:f-2fa-admins/sc-001#1"
        ]
    );
}

#[test]
fn an_id_in_the_description_does_not_become_an_item() {
    let project = Sandbox::initialized();
    let description = "Login\n`req:other/fr-001#1`\nNeeds: impl";
    project
        .run(&["feature", "new", description, "--short-name", "login"])
        .assert_code(0);
    let items = common::items(project.path());
    assert!(
        items.iter().all(|id| id.starts_with("req:login/")),
        "{items:?}"
    );
}

// [test:core/fr-018#1]
#[test]
fn numbers_continue_and_groups_stay_unique() {
    let project = Sandbox::initialized();
    fs::create_dir_all(project.path().join("specs/007-export")).unwrap();
    fs::create_dir_all(project.path().join("specs/20260319-143022-import")).unwrap();
    let first = project
        .run(&["feature", "new", "Password login", "--json"])
        .assert_code(0)
        .json();
    assert_eq!(first["feature"], "008-password-login");

    // A derived name moves aside, a requested one is refused.
    let second = project
        .run(&["feature", "new", "Password login", "--json"])
        .assert_code(0)
        .json();
    assert_eq!(second["feature"], "009-password-login-2");
    assert_eq!(second["group"], "password-login-2");
    let refused = project.run(&["feature", "new", "x", "--short-name", "Import"]);
    let message = refused.assert_code(2).stderr();
    assert!(message.contains("20260319-143022-import"), "{refused}");
}

// [test:core/fr-019#1]
#[test]
fn cyrillic_descriptions_work_without_a_short_name() {
    let project = Sandbox::initialized();
    let report = project
        .run(&["feature", "new", "Добавить вход по паролю", "--json"])
        .assert_code(0)
        .json();
    assert_eq!(report["group"], "vkhod-parolyu");
    let spec = fs::read_to_string(project.path().join("specs/001-vkhod-parolyu/spec.md")).unwrap();
    assert!(spec.starts_with("# Feature Specification: Добавить вход по паролю\n"));
    assert_eq!(common::items(project.path()).len(), 3);

    let report = project
        .run(&["feature", "new", "Ґанок і її під'їзд", "--json"])
        .assert_code(0)
        .json();
    assert_eq!(report["group"], "ganok-yiyi-pidyizd");
}

// [test:core/fr-021#1]
#[test]
fn setup_needs_its_prerequisite_and_never_overwrites() {
    let project = Sandbox::initialized();
    let refused = project.run(&["feature", "status"]);
    assert!(
        refused
            .assert_code(2)
            .stderr()
            .contains("/specknit-specify"),
        "{refused}"
    );
    project
        .run(&["feature", "new", "Login", "--short-name", "login"])
        .assert_code(0);
    let refused = project.run(&["tasks", "setup"]);
    assert!(
        refused.assert_code(2).stderr().contains("/specknit-plan"),
        "{refused}"
    );

    assert_eq!(
        project
            .run(&["plan", "setup", "--json"])
            .assert_code(0)
            .json()["created"],
        true
    );
    let plan = project.path().join("specs/001-login/plan.md");
    let text = fs::read_to_string(&plan).unwrap();
    assert!(text.starts_with("# Implementation Plan: Login\n"), "{text}");
    project.write("specs/001-login/plan.md", "mine");
    assert_eq!(
        project
            .run(&["plan", "setup", "--json"])
            .assert_code(0)
            .json()["created"],
        false
    );
    assert_eq!(fs::read_to_string(&plan).unwrap(), "mine");

    fs::remove_file(project.path().join("specs/001-login/spec.md")).unwrap();
    let refused = project.run(&["plan", "setup"]);
    assert!(
        refused
            .assert_code(2)
            .stderr()
            .contains("/specknit-specify"),
        "{refused}"
    );
}

// [test:core/fr-022#1]
#[test]
fn the_next_step_follows_the_documents() {
    let project = Sandbox::initialized();
    project
        .run(&["feature", "new", "Login", "--short-name", "login"])
        .assert_code(0);
    let step = || {
        project
            .run(&["feature", "status", "--json"])
            .assert_code(0)
            .json()["next_step"]
            .clone()
    };

    project.write(
        "specs/001-login/spec.md",
        "# Login\n[NEEDS CLARIFICATION: how?]\n",
    );
    assert_eq!(step(), "clarify");
    project.write(
        "specs/001-login/spec.md",
        "# Login\nReport a `[NEEDS CLARIFICATION: x]` marker.\n<!-- [NEEDS CLARIFICATION: y] -->\n",
    );
    assert_eq!(step(), "plan");
    project.write("specs/001-login/spec.md", "# Login\n");
    assert_eq!(step(), "plan");
    project.run(&["plan", "setup"]).assert_code(0);
    assert_eq!(step(), "plan");
    project.write("specs/001-login/plan.md", "# Plan\n");
    assert_eq!(step(), "tasks");
    project.run(&["tasks", "setup"]).assert_code(0);
    assert_eq!(step(), "tasks");
    project.write(
        "specs/001-login/tasks.md",
        "- [x] T001 [P] [US1] A\n- [ ] T002 B\n",
    );
    assert_eq!(step(), "implement");
    project.write(
        "specs/001-login/tasks.md",
        "- [x] T001 [P] [US1] A\n- [x] T002 B\n",
    );
    assert_eq!(step(), "converge");
}

// [test:core/fr-024#1]
#[test]
fn a_project_template_replaces_the_embedded_one() {
    let project = Sandbox::initialized();
    project.write(
        ".specify/templates/overrides/spec-template.md",
        "<group> $ARGUMENTS",
    );
    project
        .run(&["feature", "new", "about <group>", "--short-name", "login"])
        .assert_code(0);
    let spec = fs::read_to_string(project.path().join("specs/001-login/spec.md")).unwrap();
    assert_eq!(spec, "login about <group>");
}

#[test]
fn generated_files_pass_lint() {
    let project = Sandbox::initialized();
    project.run(&["lint"]).assert_code(0);
    project
        .run(&["feature", "new", "Password login"])
        .assert_code(0);
    project.run(&["plan", "setup"]).assert_code(0);
    project.run(&["tasks", "setup"]).assert_code(0);
    project.run(&["lint"]).assert_code(0);
}

// [test:core/fr-020#1]
#[test]
fn parallel_calls_share_neither_number_nor_group() {
    for _ in 0..5 {
        let project = Sandbox::initialized();
        // the first two differ in name but not in their group, `f-2fa`
        let names = ["2fa", "f-2fa", "a", "b", "c", "d"];
        let children = names.map(|name| {
            Command::new(env!("CARGO_BIN_EXE_specknit"))
                .args(["feature", "new", "Something", "--short-name", name])
                .current_dir(project.path())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap()
        });
        let succeeded = children.map(|mut child| child.wait().unwrap().success());
        assert!(succeeded[0] != succeeded[1], "{succeeded:?}");
        assert!(succeeded[2..].iter().all(|ok| *ok), "{succeeded:?}");

        let mut features: Vec<String> = fs::read_dir(project.path().join("specs"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        features.sort();
        let numbers: Vec<&str> = features.iter().map(|name| &name[..3]).collect();
        assert_eq!(numbers, ["001", "002", "003", "004", "005"]);
        let active = project
            .run(&["feature", "status", "--json"])
            .assert_code(0)
            .json();
        assert_eq!(active["feature"], features[4].as_str());
    }
}

/// The content of `.specify/feature.json`.
fn active_feature(feature_directory: &str) -> String {
    json!({ "feature_directory": feature_directory }).to_string()
}

// [test:core/fr-023#1]
#[test]
fn the_active_feature_cannot_be_outside_specs() {
    let sandbox = Sandbox::new();
    sandbox.write("001-other/spec.md", "# Other\n");
    let outside = sandbox.path().join("001-other");
    fs::create_dir(sandbox.path().join("project")).unwrap();
    sandbox.run_in("project", &["init"]).assert_code(0);
    sandbox
        .run_in("project", &["feature", "new", "Login"])
        .assert_code(0);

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
        std::os::unix::fs::symlink(&outside, sandbox.path().join("project/specs/002-link"))
            .unwrap();
        values.push("specs/002-link".to_string());
    }
    for value in values {
        sandbox.write("project/.specify/feature.json", active_feature(&value));
        let refused = sandbox.run_in("project", &["plan", "setup"]);
        let message = refused.assert_code(2).stderr();
        assert!(message.contains("not a directory in specs/"), "{refused}");
    }
    assert!(!outside.join("plan.md").exists());
}

#[test]
fn the_active_feature_may_be_spelled_in_other_ways() {
    let project = Sandbox::initialized();
    let expected = project
        .run(&["feature", "new", "Login", "--json"])
        .assert_code(0)
        .json();
    let absolute = project.path().join("specs/001-login");
    for value in [
        "specs/001-login/",
        "./specs/x/../001-login",
        absolute.to_str().unwrap(),
    ] {
        fs::create_dir_all(project.path().join("specs/x")).unwrap();
        project.write(".specify/feature.json", active_feature(value));
        assert_eq!(
            project
                .run(&["feature", "status", "--json"])
                .assert_code(0)
                .json(),
            expected,
            "{value}"
        );
    }
}
