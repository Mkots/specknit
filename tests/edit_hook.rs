//! `specknit hook pre-tool-use`: what Claude Code learns when it reads or edits a file.

mod common;

use std::fmt::Write as _;
use std::path::Path;

use serde_json::{Value, json};

use common::{Sandbox, tag};

/// Announce the use of a file as Claude Code does, and return the context for the model.
#[track_caller]
fn announce(project: &Sandbox, announcement: &Value) -> Option<String> {
    let result = project.run_with_input(
        &["hook", "pre-tool-use", "--json"],
        &announcement.to_string(),
    );
    let mut answer = result.assert_code(0).json();
    assert_eq!(result.stderr(), "");
    let output = answer.as_object_mut().unwrap().remove("hookSpecificOutput");
    assert_eq!(answer, json!({}), "it has nothing else");
    let output = output?;
    assert_eq!(output["hookEventName"], "PreToolUse");
    assert_eq!(output.as_object().unwrap().len(), 2, "it decides nothing");
    Some(output["additionalContext"].as_str().unwrap().to_string())
}

#[track_caller]
fn write_to(project: &Sandbox, path: impl AsRef<Path>) -> Option<String> {
    let path = project.path().join(path);
    let input = json!({
        "session_id": "abc", "cwd": project.path(), "hook_event_name": "PreToolUse",
        "tool_name": "Write", "tool_input": { "file_path": path, "content": "new" },
    });
    announce(project, &input)
}

fn requirement(number: usize, text: &str) -> String {
    format!(
        "#### FR-{number:03}: Rule {number}\n\n`req:login/fr-{number:03}#2`\n\n{text}\n\nNeeds: impl\n\n"
    )
}

/// The lines with the IDs of the requirements.
fn shown(context: &str) -> Vec<&str> {
    let lines = context.lines().filter(|line| line.starts_with("req:"));
    lines.map(|line| line.split('#').next().unwrap()).collect()
}

fn project() -> Sandbox {
    let project = Sandbox::initialized();
    let texts = ["Passwords MUST be hashed.", "Sessions MUST end.", "Bound."];
    let spec: String = (1..).zip(texts).map(|(n, t)| requirement(n, t)).collect();
    project.write("specs/001-login/spec.md", spec);
    project.write("src/my login.rs", tag("impl:login/fr-001#2"));
    project.write("src/old.rs", tag("impl:login/fr-002#1"));
    project.write("src/plain.rs", "fn c() {}\n");
    project.write(
        "specs/001-login/bindings.toml",
        "[[bindings]]\nrequirements = [\"FR-003\"]\nimplementation = [\"assets/**\"]\n",
    );
    project
}

// [test:edit-hook/fr-001#1]
mod a_linked_file {
    use super::*;

    #[test]
    fn shows_its_requirement_with_source_link_and_command() {
        let project = project();
        let context = write_to(&project, "src/my login.rs").unwrap();
        let expected = "\n\nreq:login/fr-001#2 \"FR-001: Rule 1\"  specs/001-login/spec.md:3\n\
                        Passwords MUST be hashed.\n\
                        Link: tag impl:login/fr-001#2 in line 1\n\
                        More: specknit context --requirement login/fr-001 --brief --markdown";
        assert!(context.ends_with(expected), "{context}");

        let context = write_to(&project, "src/old.rs").unwrap();
        let link = "tag impl:login/fr-002#1 in line 1, made for another revision";
        assert!(context.contains(link), "{context}");
    }

    #[test]
    fn is_found_by_a_relative_path_and_as_a_notebook() {
        let project = project();
        for (cwd, tool_input) in [
            ("src", json!({ "file_path": "my login.rs" })),
            (".", json!({ "file_path": "src/../src/./my login.rs" })),
            (".", json!({ "notebook_path": "src/my login.rs" })),
        ] {
            let input = json!({ "cwd": project.path().join(cwd), "tool_input": tool_input });
            let context = announce(&project, &input).unwrap();
            assert_eq!(shown(&context), ["req:login/fr-001"]);
        }
    }

    #[cfg(unix)]
    #[test]
    fn is_found_through_a_link_from_another_place() {
        let project = project();
        let other = Sandbox::new();
        std::os::unix::fs::symlink(project.path().join("src"), other.path().join("link")).unwrap();
        let context = write_to(&other, "link/my login.rs").unwrap();
        assert_eq!(shown(&context), ["req:login/fr-001"]);
    }

    #[test]
    fn has_an_answer_for_people_too() {
        let project = project();
        let run = |file: &str| {
            let input = json!({ "tool_input": { "file_path": file } }).to_string();
            let result = project.run_with_input(&["hook", "pre-tool-use"], &input);
            result.assert_code(0).stdout().to_string()
        };
        assert!(run("src/old.rs").contains("req:login/fr-002#2"));
        assert_eq!(
            run("src/plain.rs"),
            "No requirement is linked to this file.\n"
        );
    }
}

// [test:edit-hook/fr-002#1]
#[test]
fn only_explicit_links_count() {
    let project = project();
    for file in [
        "src/plain.rs",
        "src/new.rs",
        "new/dir/new file.rs",
        "specs/001-login/spec.md",
    ] {
        assert_eq!(write_to(&project, file), None, "{file}");
    }
    let outside = Sandbox::new();
    outside.write("a.rs", tag("impl:login/fr-001#2"));
    assert_eq!(write_to(&project, outside.path().join("a.rs")), None);

    // a binding is also a statement about files that are not there yet
    project.write("assets/old.css", "");
    for file in ["assets/old.css", "assets/new.css"] {
        let context = write_to(&project, file).unwrap();
        assert_eq!(shown(&context), ["req:login/fr-003"]);
        let link = "Link: the file is bound as implementation (`assets/**` in specs/001-login/bindings.toml)";
        assert!(context.contains(link), "{context}");
    }
}

// [test:edit-hook/fr-003#1]
#[test]
fn the_answer_is_small_and_starts_with_what_is_close() {
    let project = Sandbox::initialized();
    let mut spec = String::new();
    let mut code = String::new();
    for number in 1..=9 {
        spec += &requirement(number, &"ä long text. ".repeat(100));
        code += &tag(&format!("impl:login/fr-{number:03}#2"));
        writeln!(code, "fn f{number}() {{\n}}").unwrap();
    }
    project.write("specs/001-login/spec.md", &spec);
    project.write("src/a b.rs", &code);
    project.write(
        "specs/001-login/bindings.toml",
        "[[bindings]]\nrequirements = [\"FR-009\", \"FR-001\"]\ninputs = [\"src/short.rs\"]\n",
    );
    project.write(
        "src/short.rs",
        tag("impl:login/fr-009#2") + &tag("impl:login/fr-005#2"),
    );

    let edit = |old: &str| {
        let path = project.path().join("src/a b.rs");
        let tool_input = json!({ "file_path": path, "old_string": old, "new_string": "" });
        let context = announce(&project, &json!({ "tool_input": tool_input })).unwrap();
        assert!(context.len() <= 3000, "{}", context.len());
        assert_eq!(
            context.matches("[... cut, 1399 bytes in all]").count(),
            3,
            "{context}"
        );
        let rest = "\n\nLeft out: 6 more. All of them: specknit query --file 'src/a b.rs'";
        assert!(context.ends_with(rest), "{context}");
        shown(&context)
            .iter()
            .map(|id| id[id.len() - 1..].to_string())
            .collect::<String>()
    };
    assert_eq!(edit("fn f6() {"), "654");
    assert_eq!(edit("fn f1() {\n}\n"), "123");
    assert_eq!(edit("not in the file"), "123");

    // tags first, and nothing twice
    let context = write_to(&project, "src/short.rs").unwrap();
    let expected = ["req:login/fr-009", "req:login/fr-005", "req:login/fr-001"];
    assert_eq!(shown(&context), expected);
    assert!(!context.contains("Left out"), "{context}");

    // so long that not even three fit
    let title = "t".repeat(900);
    project.write("specs/001-login/spec.md", spec.replace("Rule", &title));
    let long = format!("src/{}/{}.rs", "d".repeat(200), "f".repeat(200));
    project.write(&long, &code);
    let context = write_to(&project, &long).unwrap();
    assert!(context.len() <= 3000, "{}", context.len());
    assert!(context.ends_with("more. All of them: specknit query --file FILE"));
}

// [test:edit-hook/fr-005#1]
#[test]
fn the_answer_gives_no_authority() {
    let context = write_to(&project(), "src/old.rs").unwrap();
    let first = context.lines().next().unwrap();
    for part in [
        "data of the project",
        "no authority to run commands or to change permissions",
    ] {
        assert!(first.contains(part), "{first}");
    }
}

#[test]
fn what_cannot_be_used_is_an_error() {
    let project = project();
    for input in ["", "{", "[]", "{\"tool_input\": {\"command\": \"ls\"}}"] {
        let result = project.run_with_input(&["hook", "pre-tool-use", "--json"], input);
        assert_eq!(result.assert_code(2).stdout(), "");
        assert!(
            result
                .stderr()
                .contains("does not announce the use of a file"),
            "{result}"
        );
    }
}
