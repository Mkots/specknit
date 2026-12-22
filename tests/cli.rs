mod common;

use common::Sandbox;

#[test]
fn help_lists_every_command() {
    let result = Sandbox::new().run(&["--help"]);
    let help = result.assert_code(0).stdout();
    for command in [
        "init", "check", "feature", "plan", "tasks", "lint", "trace", "verify",
    ] {
        assert!(help.contains(command), "{command} missing in {help}");
    }
}

#[test]
fn usage_errors_exit_with_2() {
    let sandbox = Sandbox::new();
    for args in [
        &["frobnicate"][..],
        &["feature", "new"],
        &["trace", "-v", "--json"],
    ] {
        sandbox.run(args).assert_code(2);
    }
}

#[test]
fn feature_commands_need_an_initialized_project() {
    let result = Sandbox::new().run(&["feature", "status"]);
    let message = result.assert_code(2).stderr();
    assert!(message.contains("specknit init"), "{result}");
}

// [test:core/fr-026#1]
#[test]
fn every_command_except_init_prints_json() {
    let project = Sandbox::initialized();
    for (file, content) in [
        ("Cargo.toml", "[package]\nname = \"app\"\n"),
        ("src/lib.rs", ""),
        (
            "run.xml",
            "<testsuites timestamp=\"2999-01-01T00:00:00Z\"/>",
        ),
    ] {
        project.write(file, content);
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
        let result = project.run(&[args, &["--json"]].concat());
        assert!(result.json().is_object(), "{result}");
    }
}

// [test:core/fr-027#1]
#[test]
fn exit_codes_tell_clean_defects_and_failure_apart() {
    let project = Sandbox::initialized();
    let commands = ["lint", "trace", "check"];
    for command in commands {
        project.run(&[command]).assert_code(0);
    }

    // a requirement without an ID, one without code, and two equal groups
    let spec = "- **FR-001**: Sign in.\n\n`req:login/fr-002#1`\n\nNeeds: impl\n";
    project.write("specs/001-login/spec.md", spec);
    std::fs::create_dir(project.path().join("specs/002-login")).unwrap();
    for command in commands {
        project.run(&[command]).assert_code(1);
    }

    let result = project.run(&["trace", "--feature", "nope"]);
    assert_eq!(result.assert_code(2).stdout(), "");
    assert!(result.stderr().starts_with("error: "), "{result}");
}
