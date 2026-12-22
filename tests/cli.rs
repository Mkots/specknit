mod common;

use common::{code, specknit, stderr, stdout};

#[test]
fn help_lists_every_command() {
    let dir = tempfile::tempdir().unwrap();
    let output = specknit(dir.path(), &["--help"]);
    assert_eq!(code(&output), 0);
    let help = stdout(&output);
    for command in [
        "init", "check", "feature", "plan", "tasks", "lint", "trace", "verify",
    ] {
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

// [test:core/fr-026#1]
#[test]
fn every_command_except_init_prints_json() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(code(&specknit(dir.path(), &["init"])), 0);
    for (file, content) in [
        ("Cargo.toml", "[package]\nname = \"app\"\n"),
        ("src/lib.rs", ""),
        (
            "run.xml",
            "<testsuites timestamp=\"2999-01-01T00:00:00Z\"/>",
        ),
    ] {
        let path = dir.path().join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    for args in [
        &["feature", "new", "Login"][..],
        &["feature", "status"],
        &["plan", "setup"],
        &["tasks", "setup"],
        &["check"],
        &["lint"],
        &["trace"],
        &["trace", "--feature", "login"],
        &["verify", "--results", "run.xml"],
    ] {
        let output = specknit(dir.path(), &[args, &["--json"]].concat());
        let json: serde_json::Value = serde_json::from_str(&stdout(&output))
            .unwrap_or_else(|error| panic!("{args:?}: {error}: {}", stderr(&output)));
        assert!(json.is_object(), "{args:?}: {json}");
    }
}

// [test:core/fr-027#1]
#[test]
fn exit_codes_tell_clean_defects_and_failure_apart() {
    let dir = tempfile::tempdir().unwrap();
    let commands = ["lint", "trace", "check"];
    assert_eq!(code(&specknit(dir.path(), &["init"])), 0);
    for command in commands {
        assert_eq!(code(&specknit(dir.path(), &[command])), 0, "{command}");
    }

    // a requirement without an ID, one without code, and two equal groups
    let spec = "- **FR-001**: Sign in.\n\n`req:login/fr-002#1`\n\nNeeds: impl\n";
    for feature in ["001-login", "002-login"] {
        std::fs::create_dir_all(dir.path().join("specs").join(feature)).unwrap();
    }
    std::fs::write(dir.path().join("specs/001-login/spec.md"), spec).unwrap();
    for command in commands {
        assert_eq!(code(&specknit(dir.path(), &[command])), 1, "{command}");
    }

    let output = specknit(dir.path(), &["trace", "--feature", "nope"]);
    assert_eq!((code(&output), stdout(&output).as_str()), (2, ""));
    assert!(stderr(&output).starts_with("error: "), "{output:?}");
}
