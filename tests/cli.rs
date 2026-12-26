mod common;

use std::collections::BTreeSet;

use common::Sandbox;
use specknit::cli::areas::{self, AREAS};

/// The groups of a text: each heading that `heading` recognizes, with the
/// commands that `command` finds in the lines below it.
fn groups<'a>(
    text: &'a str,
    heading: impl Fn(&'a str) -> Option<&'a str>,
    command: impl Fn(&'a str) -> Vec<&'a str>,
) -> Vec<(&'a str, BTreeSet<&'a str>)> {
    let mut groups: Vec<(&str, BTreeSet<&str>)> = Vec::new();
    for line in text.lines() {
        if let Some(name) = heading(line) {
            groups.push((name, BTreeSet::new()));
        } else if let Some((_, commands)) = groups.last_mut() {
            commands.extend(command(line));
        }
    }
    groups.retain(|(_, commands)| !commands.is_empty());
    groups
}

fn groups_of_help(help: &str) -> Vec<(&str, BTreeSet<&str>)> {
    let (commands, _) = help.split_once("\n`specknit help").unwrap();
    let (_, commands) = commands.split_once("Usage:").unwrap();
    groups(
        commands,
        |line| {
            let (name, _) = line.split_once(": ")?;
            (!name.starts_with(' ')).then_some(name)
        },
        |line| line.split_whitespace().take(1).collect(),
    )
}

// [test:areas/fr-001#1]
#[test]
fn help_shows_every_command_in_its_area() {
    let sandbox = Sandbox::new();
    let result = sandbox.run(&["--help"]);
    let help = result.assert_code(0).stdout();
    let groups = groups_of_help(help);
    let names: Vec<_> = groups.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["Core", "Delivery", "Migration"], "{help}");
    for (index, command) in [(0, "gate"), (1, "tasks"), (2, "parity")] {
        assert!(groups[index].1.contains(command), "{help}");
    }
    let shown: usize = groups.iter().map(|(_, commands)| commands.len()).sum();
    assert_eq!(areas::command().get_subcommands().count(), shown);
    for text in [
        "Usage: specknit",
        "--profile <PROFILE>",
        "Exit codes: 0 clean",
    ] {
        assert!(help.contains(text), "{text} missing in {help}");
    }
    assert!(!help.contains('\u{1b}'), "{help:?}");
    assert_eq!(sandbox.run(&["help"]).assert_code(0).stdout(), help);
}

// [test:areas/fr-002#1]
#[test]
fn every_command_has_one_area() {
    let command = areas::command();
    let mut known: Vec<&str> = command.get_subcommands().map(|c| c.get_name()).collect();
    let mut placed: Vec<&str> = AREAS
        .iter()
        .flat_map(|area| area.commands)
        .copied()
        .collect();
    known.sort_unstable();
    placed.sort_unstable();
    assert_eq!(placed, known, "see src/cli/areas.rs");
}

// [test:areas/fr-003#2]
#[test]
fn the_documentation_has_the_same_areas() {
    let page = include_str!("../docs/reference/commands.md");
    let (commands, _) = page.split_once("\n## Options").unwrap();
    let groups = groups(
        commands,
        |line| line.strip_prefix("## "),
        |line| {
            let cell = line
                .strip_prefix("| `")
                .and_then(|row| row.split(" | ").next());
            let calls = cell
                .into_iter()
                .flat_map(|cell| cell.split("specknit ").skip(1));
            calls
                .filter_map(|call| call.split([' ', '`']).next())
                .collect()
        },
    );
    let help = AREAS.map(|area| (area.name, area.commands.iter().copied().collect()));
    assert_eq!(groups, help);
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

// [test:core/fr-032#1]
/// Only Linux has `/dev/full`, a device that is always full.
#[cfg(target_os = "linux")]
mod output_that_cannot_be_written {
    use std::process::Command;

    use super::*;
    use crate::common::CliResult;

    /// Run `specknit` with its output on a device that is always full.
    fn run(project: &Sandbox, args: &str) -> CliResult {
        let specknit = env!("CARGO_BIN_EXE_specknit");
        let command = format!("'{specknit}' {args} > /dev/full");
        project.run_program("sh", &["-c", &command])
    }

    #[test]
    fn is_an_error_of_a_clean_command() {
        let project = Sandbox::initialized();
        project.write("specs/001-login/spec.md", "# Login\n");
        for args in [
            "init",
            "check",
            "lint",
            "lint --json",
            "trace --json",
            "trace --feature login",
            "trace --feature login --json",
        ] {
            let result = run(&project, args);
            let message = result.assert_code(2).stderr();
            let expected = "error: cannot write the standard output: ";
            assert!(message.starts_with(expected), "{result}");
        }
    }

    #[test]
    fn does_not_hide_defects_or_other_reports() {
        let project = Sandbox::initialized();
        project.write("specs/001-login/spec.md", "- **FR-001**: Sign in.\n");
        let result = run(&project, "lint --html-report lint.html");
        let message = result.assert_code(1).stderr();
        assert!(message.contains("standard output"), "{result}");
        assert!(project.read("lint.html").contains("FR-001"));
    }

    #[test]
    fn does_not_panic_without_an_error_stream() {
        let project = Sandbox::initialized();
        run(&project, "lint 2> /dev/full").assert_code(2);
    }

    #[test]
    fn is_no_error_if_the_reader_is_gone() {
        let project = Sandbox::initialized();
        for command in ["lint", "trace", "check"] {
            let (reader, writer) = std::io::pipe().unwrap();
            drop(reader);
            let output = Command::new(env!("CARGO_BIN_EXE_specknit"))
                .args([command, "--json"])
                .current_dir(project.path())
                .stdout(writer)
                .output()
                .unwrap();
            assert_eq!(output.status.code(), Some(0), "{command}: {output:?}");
            assert!(output.stderr.is_empty(), "{command}: {output:?}");
        }
    }
}
