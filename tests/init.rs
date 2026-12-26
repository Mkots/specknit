mod common;

use std::fs;

use common::Sandbox;

const SPEC_TEMPLATE: &str = ".specify/templates/spec-template.md";
const CONSTITUTION: &str = ".specify/memory/constitution.md";

// [test:core/fr-012#1]
#[test]
fn scaffolds_a_fresh_directory_with_no_items() {
    let sandbox = Sandbox::new();
    sandbox.run(&["init", "new/project"]).assert_code(0);
    let root = sandbox.path().join("new/project");
    for name in ["constitution", "spec", "plan", "tasks", "checklist"] {
        let path = format!(".specify/templates/{name}-template.md");
        assert!(root.join(&path).is_file(), "{path}");
    }
    assert!(root.join(CONSTITUTION).is_file());
    assert_eq!(common::items(&root), Vec::<String>::new());
}

#[test]
fn a_second_run_changes_nothing() {
    let project = Sandbox::initialized();
    let result = project.run(&["init"]);
    let report = result.assert_code(0).stdout();
    assert!(report.contains(": 0 files written"), "{result}");
}

// [test:core/fr-013#1]
#[test]
fn edited_files_are_kept_unless_forced() {
    let project = Sandbox::initialized();
    let template = project.path().join(SPEC_TEMPLATE);
    project.write(SPEC_TEMPLATE, "mine");

    let result = project.run(&["init"]);
    let report = result.assert_code(0).stdout();
    assert!(report.contains(SPEC_TEMPLATE), "{result}");
    assert_eq!(fs::read_to_string(&template).unwrap(), "mine");

    project.run(&["init", "--force"]).assert_code(0);
    assert_ne!(fs::read_to_string(&template).unwrap(), "mine");
}

#[test]
fn a_file_that_was_there_before_init_is_kept() {
    let project = Sandbox::new();
    let template = project.path().join(SPEC_TEMPLATE);
    project.write(SPEC_TEMPLATE, "mine");
    project.run(&["init"]).assert_code(0);
    assert_eq!(fs::read_to_string(&template).unwrap(), "mine");
}

#[test]
fn unedited_files_from_an_older_version_are_updated() {
    let project = Sandbox::initialized();
    let template = project.path().join(SPEC_TEMPLATE);
    let current = fs::read_to_string(&template).unwrap();
    // Pretend an older version installed other text.
    project.write(SPEC_TEMPLATE, "older");
    let manifest_path = project.path().join(".specify/specknit.json");
    let manifest = fs::read_to_string(&manifest_path).unwrap().replace(
        &specknit::testing::scaffold::hash(current.as_bytes()),
        &specknit::testing::scaffold::hash(b"older"),
    );
    fs::write(&manifest_path, manifest).unwrap();

    project.run(&["init"]).assert_code(0);
    assert_eq!(fs::read_to_string(&template).unwrap(), current);
}

#[test]
fn converted_line_endings_are_not_an_edit() {
    let project = Sandbox::initialized();
    let template = project.path().join(SPEC_TEMPLATE);
    let text = fs::read_to_string(&template).unwrap();
    project.write(SPEC_TEMPLATE, text.replace('\n', "\r\n"));
    let result = project.run(&["init"]);
    let report = result.assert_code(0).stdout();
    assert!(!report.contains(SPEC_TEMPLATE), "{result}");
}

// [test:core/fr-014#1]
#[test]
fn the_constitution_survives_force() {
    let project = Sandbox::initialized();
    let constitution = project.path().join(CONSTITUTION);
    project.write(CONSTITUTION, "our rules");
    project.run(&["init", "--force"]).assert_code(0);
    assert_eq!(fs::read_to_string(&constitution).unwrap(), "our rules");
}

#[test]
fn unknown_agents_are_refused_before_anything_is_written() {
    let project = Sandbox::new();
    project.run(&["init", "--agent", "nobody"]).assert_code(2);
    assert!(!project.path().join(".specify").exists());
}

// [test:core/fr-015#1]
#[test]
fn git_does_not_see_the_lock_file() {
    let project = Sandbox::initialized();
    project.run(&["feature", "new", "Login"]).assert_code(0);
    assert!(project.path().join(".specify/feature.lock").exists());
    project.run_program("git", &["init"]).assert_code(0);
    let result = project.run_program("git", &["status", "--porcelain", "--untracked-files=all"]);
    let status = result.assert_code(0).stdout();
    assert!(status.contains(".specify/feature.json"), "{status}");
    assert!(!status.contains("feature.lock"), "{status}");
}

// [test:core/fr-016#1]
#[test]
fn check_tells_a_healthy_project_from_a_broken_one() {
    let project = Sandbox::new();
    project.run(&["check"]).assert_code(1);

    project.run(&["init"]).assert_code(0);
    project.run(&["check"]).assert_code(0);

    // Editing a template is allowed, losing one is not.
    let template = project.path().join(SPEC_TEMPLATE);
    project.write(SPEC_TEMPLATE, "mine");
    project.run(&["check"]).assert_code(0);
    fs::remove_file(&template).unwrap();
    let result = project.run(&["check", "--json"]);
    let report = result.assert_code(1).stdout();
    assert!(report.contains("spec-template.md is missing"), "{result}");
}

#[test]
fn check_reports_features_that_share_a_group() {
    let project = Sandbox::initialized();
    for name in ["001-login", "002-login"] {
        fs::create_dir_all(project.path().join("specs").join(name)).unwrap();
    }
    let result = project.run(&["check"]);
    let report = result.assert_code(1).stdout();
    assert!(report.contains("001-login and 002-login"), "{result}");
}
