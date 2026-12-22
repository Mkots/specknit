mod common;

use common::{code, specknit, stderr, stdout};

#[test]
fn help_lists_every_command() {
    let dir = tempfile::tempdir().unwrap();
    let output = specknit(dir.path(), &["--help"]);
    assert_eq!(code(&output), 0);
    let help = stdout(&output);
    for command in ["init", "check", "feature", "plan", "tasks", "lint", "trace"] {
        assert!(help.contains(command), "{command} missing in {help}");
    }
}

#[test]
fn usage_errors_exit_with_2() {
    let dir = tempfile::tempdir().unwrap();
    for args in [
        &["frobnicate"][..],
        &["feature", "new"],
        &["trace", "-v", "--json"],
    ] {
        assert_eq!(code(&specknit(dir.path(), args)), 2, "{args:?}");
    }
}

#[test]
fn feature_commands_need_an_initialized_project() {
    let dir = tempfile::tempdir().unwrap();
    let output = specknit(dir.path(), &["feature", "status"]);
    assert_eq!(code(&output), 2);
    assert!(stderr(&output).contains("specknit init"));
}
