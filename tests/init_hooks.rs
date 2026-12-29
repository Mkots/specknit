//! `specknit init --hooks`: an entry in the settings of Claude Code, which
//! belong to the user, and the command in it.

mod common;

use std::path::Path;

use serde_json::{Value, json};

use common::{CliResult, Sandbox};

const FILE: &str = ".claude/settings.json";

#[track_caller]
fn install(project: &Sandbox, options: &[&str]) -> String {
    let result = project.run(&[&["init", "--hooks"], options].concat());
    result.assert_code(0).stdout().to_string()
}

fn settings(project: &Sandbox) -> Value {
    serde_json::from_str(&project.read(FILE)).unwrap()
}

/// The entry in a project without settings.
fn entry() -> Value {
    let project = Sandbox::initialized();
    install(&project, &[]);
    let settings = settings(&project);
    let entry = settings["hooks"]["PreToolUse"][0].clone();
    assert_eq!(settings, json!({ "hooks": { "PreToolUse": [entry] } }));
    entry
}

// [test:edit-hook/fr-004#1]
#[cfg(unix)]
mod the_installed_command {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    /// Run it as Claude Code does, with only this directory and the system on
    /// the `PATH`.
    fn run(project: &Sandbox, bin: &Path, file: &str) -> CliResult {
        let entry = entry();
        let command = entry["hooks"][0]["command"].as_str().unwrap();
        let input = json!({ "tool_input": { "file_path": project.path().join(file) } });
        let path = format!("{}:/usr/bin:/bin", bin.display());
        project.run_program_with_input(
            "sh",
            &["-c", command],
            &input.to_string(),
            &[("PATH", &path)],
        )
    }

    /// A program with the name of specknit.
    fn fake(script: &str) -> Sandbox {
        let bin = Sandbox::new();
        bin.write("specknit", format!("#!/bin/sh\n{script}\n"));
        let mode = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(bin.path().join("specknit"), mode).unwrap();
        bin
    }

    #[test]
    fn informs_and_never_refuses_an_edit() {
        let project = Sandbox::initialized();
        let spec = "`req:login/fr-001#1`\n\nSign in.\n\nNeeds: impl\n";
        project.write("specs/001-login/spec.md", spec);
        project.write("a.rs", common::tag("impl:login/fr-001#1"));
        let real = Path::new(env!("CARGO_BIN_EXE_specknit")).parent().unwrap();
        let answer = run(&project, real, "a.rs");
        assert!(
            answer.assert_code(0).stdout().contains("Sign in."),
            "{answer}"
        );

        project.write("specs/001-login/bindings.toml", "broken");
        let result = run(&project, real, "a.rs");
        assert_eq!(result.assert_code(1).stdout(), "");
        assert!(
            result.stderr().contains("specs/001-login/bindings.toml:1"),
            "{result}"
        );

        let old = fake("echo \"error: unrecognized subcommand 'hook'\" >&2; exit 2");
        let result = run(&project, old.path(), "a.rs");
        assert!(
            result.assert_code(1).stderr().contains("unrecognized"),
            "{result}"
        );

        let result = run(&project, Sandbox::new().path(), "a.rs");
        assert!(
            result.assert_code(1).stderr().contains("not found"),
            "{result}"
        );
    }

    #[test]
    fn has_a_time_limit_and_runs_before_edits() {
        let entry = entry();
        assert_eq!(entry["hooks"][0]["timeout"], 10);
        assert_eq!(entry["matcher"], "Read|Edit|Write|NotebookEdit");
    }
}

// [test:edit-hook/fr-006#1]
#[test]
fn only_the_option_touches_the_settings() {
    let project = Sandbox::initialized();
    assert!(!project.path().join(FILE).exists());
    let output = install(&project, &["--dry-run"]);
    assert!(
        output.contains(&format!("Would create:\n  {FILE}")),
        "{output}"
    );
    assert!(!project.path().join(FILE).exists());

    project.write(FILE, "{}");
    project.run(&["init", "--force"]).assert_code(0);
    assert_eq!(project.read(FILE), "{}");
    let output = install(&project, &["--diff"]);
    assert!(
        output.contains(&format!("Would update:\n  {FILE}")),
        "{output}"
    );
    assert!(
        output.contains("+        \"matcher\": \"Read|Edit|Write|NotebookEdit\""),
        "{output}"
    );
    assert_eq!(project.read(FILE), "{}");

    install(&project, &[]);
    assert_eq!(settings(&project)["hooks"]["PreToolUse"], json!([entry()]));
    // the project stays healthy, and nothing puts a deleted hook back
    project.run(&["check"]).assert_code(0);
    project.write(FILE, "{}");
    project.run(&["init"]).assert_code(0);
    assert_eq!(project.read(FILE), "{}");
}

// [test:edit-hook/fr-007#1]
mod settings_of_the_user {
    use super::*;

    /// All bytes of `before` are still there and in order: the hook was only
    /// inserted.
    #[track_caller]
    fn assert_inserted(before: &str, after: &str) {
        let start = before
            .bytes()
            .zip(after.bytes())
            .take_while(|(a, b)| a == b);
        let start = start.count();
        let end = before[start..].bytes().rev().zip(after.bytes().rev());
        let end = end.take_while(|(a, b)| a == b).count();
        let left = before[start..before.len() - end].trim();
        assert_eq!(left, "", "{before}\n->\n{after}");
    }

    #[test]
    fn keep_every_other_byte() {
        let other = json!({ "matcher": "Bash", "hooks": [{ "type": "command", "command": "x" }] });
        for before in [
            "{}".to_string(),
            "{\n}\n".to_string(),
            "{\n  \"z\": 1,\n  \"a\": \"}\\\"]\"\n}\n".to_string(),
            "{\n\t\"b\": [ 1,2 ],\n\t\"hooks\": {}\n}".to_string(),
            "{\r\n    \"hooks\": {\r\n        \"Stop\": []\r\n    },\r\n    \"a\": 1\r\n}\r\n"
                .to_string(),
            "{\"hooks\": {\"PreToolUse\": []}, \"z\": 0, \"a\": 1}".to_string(),
            format!("{{\n  \"hooks\": {{\n    \"PreToolUse\": [\n      {other}\n    ]\n  }}\n}}\n"),
            "{\"h\\u006foks\": {\"Stop\": []}}".to_string(),
        ] {
            let project = Sandbox::initialized();
            project.write(FILE, &before);
            let output = install(&project, &[]);
            assert!(!output.contains("Warning"), "{output}");
            let after = project.read(FILE);
            assert_inserted(&before, &after);
            assert_eq!(after.contains("\r\n"), before.contains("\r\n"));
            assert!(!after.replace("\r\n", "").contains('\r'));

            let mut expected: Value = serde_json::from_str(&before).unwrap();
            let events = &mut expected["hooks"]["PreToolUse"];
            if events.is_null() {
                *events = json!([]);
            }
            events.as_array_mut().unwrap().push(entry());
            assert_eq!(settings(&project), expected);

            let output = install(&project, &["--force"]);
            assert!(output.contains(": 0 files written"), "{output}");
            assert_eq!(project.read(FILE), after);
        }
    }

    #[test]
    fn get_a_hook_with_their_own_layout() {
        let project = Sandbox::initialized();
        project.write(FILE, "{\n    \"a\": 1\n}\n");
        install(&project, &[]);
        let expected = "{\n    \"a\": 1,\n    \"hooks\": {\n        \"PreToolUse\": [\n            {\n                \"matcher\": ";
        assert!(
            project.read(FILE).starts_with(expected),
            "{}",
            project.read(FILE)
        );
        assert!(
            project
                .read(FILE)
                .ends_with("            }\n        ]\n    }\n}\n")
        );
    }

    #[test]
    fn stay_as_they_are_when_they_are_unclear() {
        let edited = json!({ "hooks": { "PreToolUse": [{ "matcher": "Edit", "hooks": [
            { "type": "command", "command": "npx", "args": ["specknit", "hook", "pre-tool-use"] }
        ] }] } });
        // the right command, but not when a file is read, or without the limit
        let [mut narrow, mut unlimited] = [entry(), entry()];
        narrow["matcher"] = json!("Edit");
        unlimited["hooks"][0]
            .as_object_mut()
            .unwrap()
            .remove("timeout");
        let [narrow, unlimited] = [narrow, unlimited]
            .map(|entry| json!({ "hooks": { "PreToolUse": [entry] } }).to_string());
        for (before, reason) in [
            (&b""[..], "not valid JSON"),
            (b"{ // comment\n}", "not valid JSON"),
            (b"caf\xe9", "UTF-8"),
            (b"[]", "the settings cannot be extended"),
            (b"{\"hooks\": []}", "`hooks` cannot be extended"),
            (b"{\"hooks\": {}, \"hooks\": {}}", "is there twice"),
            (b"{\"hooks\": {\"PreToolUse\": {}}}", "is not a list"),
            (edited.to_string().as_bytes(), "another hook"),
            (narrow.as_bytes(), "another hook"),
            (unlimited.as_bytes(), "another hook"),
        ] {
            let project = Sandbox::initialized();
            project.write(FILE, before);
            for options in [&[][..], &["--force"]] {
                let output = install(&project, options);
                let warning = format!("Warning: {FILE} was left as it is: ");
                assert!(
                    output.contains(&warning) && output.contains(reason),
                    "{output}"
                );
                assert_eq!(std::fs::read(project.path().join(FILE)).unwrap(), before);
            }
        }
    }

    #[test]
    fn that_switch_hooks_off_are_named() {
        let project = Sandbox::initialized();
        project.write(FILE, "{\"disableAllHooks\": true}");
        assert!(install(&project, &[]).contains("switches all hooks off"));
    }

    #[cfg(unix)]
    #[test]
    fn behind_a_link_out_of_the_project_are_refused() {
        let outside = Sandbox::new();
        outside.write("other.json", "{}");
        let project = Sandbox::initialized();
        let target = outside.path().join("other.json");
        std::os::unix::fs::symlink(&target, project.path().join(FILE)).unwrap();
        project.run(&["init", "--hooks"]).assert_code(2);
        assert_eq!(outside.read("other.json"), "{}");
    }
}
