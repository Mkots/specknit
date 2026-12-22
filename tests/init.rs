mod common;

use std::fs;
use std::path::Path;
use std::process::Command;

use common::{code, specknit, stderr, stdout};

const SPEC_TEMPLATE: &str = ".specify/templates/spec-template.md";
const CONSTITUTION: &str = ".specify/memory/constitution.md";

fn init(dir: &Path, args: &[&str]) -> String {
    let output = specknit(dir, &[&["init"], args].concat());
    assert_eq!(code(&output), 0, "{}", stderr(&output));
    stdout(&output)
}

// [test:core/fr-012#1]
#[test]
fn scaffolds_a_fresh_directory_with_no_items() {
    let dir = tempfile::tempdir().unwrap();
    init(dir.path(), &["new/project"]);
    let root = dir.path().join("new/project");
    for name in ["constitution", "spec", "plan", "tasks", "checklist"] {
        let path = format!(".specify/templates/{name}-template.md");
        assert!(root.join(&path).is_file(), "{path}");
    }
    assert!(root.join(CONSTITUTION).is_file());
    assert_eq!(common::items(&root), Vec::<String>::new());
}

#[test]
fn a_second_run_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    init(dir.path(), &[]);
    assert!(init(dir.path(), &[]).contains(": 0 files written"));
}

// [test:core/fr-013#1]
#[test]
fn edited_files_are_kept_unless_forced() {
    let dir = tempfile::tempdir().unwrap();
    init(dir.path(), &[]);
    let template = dir.path().join(SPEC_TEMPLATE);
    fs::write(&template, "mine").unwrap();

    assert!(init(dir.path(), &[]).contains(SPEC_TEMPLATE));
    assert_eq!(fs::read_to_string(&template).unwrap(), "mine");

    init(dir.path(), &["--force"]);
    assert_ne!(fs::read_to_string(&template).unwrap(), "mine");
}

#[test]
fn a_file_that_was_there_before_init_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let template = dir.path().join(SPEC_TEMPLATE);
    fs::create_dir_all(template.parent().unwrap()).unwrap();
    fs::write(&template, "mine").unwrap();
    init(dir.path(), &[]);
    assert_eq!(fs::read_to_string(&template).unwrap(), "mine");
}

#[test]
fn unedited_files_from_an_older_version_are_updated() {
    let dir = tempfile::tempdir().unwrap();
    init(dir.path(), &[]);
    let template = dir.path().join(SPEC_TEMPLATE);
    let current = fs::read_to_string(&template).unwrap();
    // Pretend an older version installed other text.
    fs::write(&template, "older").unwrap();
    let manifest_path = dir.path().join(".specify/specknit.json");
    let manifest = fs::read_to_string(&manifest_path).unwrap().replace(
        &specknit::init::hash(current.as_bytes()),
        &specknit::init::hash(b"older"),
    );
    fs::write(&manifest_path, manifest).unwrap();

    init(dir.path(), &[]);
    assert_eq!(fs::read_to_string(&template).unwrap(), current);
}

#[test]
fn converted_line_endings_are_not_an_edit() {
    let dir = tempfile::tempdir().unwrap();
    init(dir.path(), &[]);
    let template = dir.path().join(SPEC_TEMPLATE);
    let text = fs::read_to_string(&template).unwrap();
    fs::write(&template, text.replace('\n', "\r\n")).unwrap();
    assert!(!init(dir.path(), &[]).contains(SPEC_TEMPLATE));
}

// [test:core/fr-014#1]
#[test]
fn the_constitution_survives_force() {
    let dir = tempfile::tempdir().unwrap();
    init(dir.path(), &[]);
    let constitution = dir.path().join(CONSTITUTION);
    fs::write(&constitution, "our rules").unwrap();
    init(dir.path(), &["--force"]);
    assert_eq!(fs::read_to_string(&constitution).unwrap(), "our rules");
}

#[test]
fn unknown_agents_are_refused_before_anything_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let output = specknit(dir.path(), &["init", "--agent", "nobody"]);
    assert_eq!(code(&output), 2);
    assert!(!dir.path().join(".specify").exists());
}

// [test:core/fr-015#1]
#[test]
fn git_does_not_see_the_lock_file() {
    let dir = tempfile::tempdir().unwrap();
    init(dir.path(), &[]);
    let output = specknit(dir.path(), &["feature", "new", "Login"]);
    assert_eq!(code(&output), 0, "{}", stderr(&output));
    assert!(dir.path().join(".specify/feature.lock").exists());
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .args(args)
            .current_dir(dir.path())
            .output()
            .expect("git runs");
        assert!(output.status.success(), "{}", stderr(&output));
        stdout(&output)
    };
    git(&["init"]);
    let status = git(&["status", "--porcelain", "--untracked-files=all"]);
    assert!(status.contains(".specify/feature.json"), "{status}");
    assert!(!status.contains("feature.lock"), "{status}");
}

// [test:core/fr-016#1]
#[test]
fn check_tells_a_healthy_project_from_a_broken_one() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(code(&specknit(dir.path(), &["check"])), 1);

    init(dir.path(), &[]);
    let output = specknit(dir.path(), &["check"]);
    assert_eq!(code(&output), 0, "{}", stdout(&output));

    // Editing a template is allowed, losing one is not.
    let template = dir.path().join(SPEC_TEMPLATE);
    fs::write(&template, "mine").unwrap();
    assert_eq!(code(&specknit(dir.path(), &["check"])), 0);
    fs::remove_file(&template).unwrap();
    let output = specknit(dir.path(), &["check", "--json"]);
    assert_eq!(code(&output), 1);
    assert!(stdout(&output).contains("spec-template.md is missing"));
}

#[test]
fn check_reports_features_that_share_a_group() {
    let dir = tempfile::tempdir().unwrap();
    init(dir.path(), &[]);
    for name in ["001-login", "002-login"] {
        fs::create_dir_all(dir.path().join("specs").join(name)).unwrap();
    }
    let output = specknit(dir.path(), &["check"]);
    assert_eq!(code(&output), 1);
    assert!(stdout(&output).contains("001-login and 002-login"));
}
