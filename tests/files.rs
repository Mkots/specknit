//! What the writing commands may touch, and what is left when a write fails.
#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

use common::{CliResult, Sandbox};

const SPEC_TEMPLATE: &str = "project/.specify/templates/spec-template.md";
const FEATURE_JSON: &str = "project/.specify/feature.json";

/// `project/` with the feature 001-login, next to a directory `outside/`.
fn project_and_outside() -> Sandbox {
    let sandbox = Sandbox::new();
    sandbox.write("outside/file", "theirs");
    run(&sandbox, &["init", "."]).assert_code(0);
    run(&sandbox, &["feature", "new", "Login"]).assert_code(0);
    sandbox
}

#[track_caller]
fn run(sandbox: &Sandbox, args: &[&str]) -> CliResult {
    fs::create_dir_all(sandbox.path().join("project")).unwrap();
    sandbox.run_in("project", args)
}

/// Put a link to `to` in the place of `at`.
#[track_caller]
fn link(sandbox: &Sandbox, to: impl AsRef<Path>, at: &str) {
    let at = sandbox.path().join(at);
    if at.is_dir() {
        fs::remove_dir_all(&at).unwrap();
    } else if at.exists() {
        fs::remove_file(&at).unwrap();
    }
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    symlink(sandbox.path().join(to), at).unwrap();
}

/// Every path below `dir` with its content, without following links.
fn snapshot(dir: &Path) -> Vec<(String, Option<Vec<u8>>)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let is_dir = entry.file_type().unwrap().is_dir();
        found.push((
            path.display().to_string(),
            (!is_dir).then(|| fs::read(&path).unwrap_or_default()),
        ));
        if is_dir {
            found.extend(snapshot(&path));
        }
    }
    found.sort();
    found
}

// [test:core/fr-028#2]
mod a_link_out_of_the_project {
    use super::*;

    #[test]
    fn is_refused_before_anything_is_written() {
        let init = &["init", "--force"][..];
        let new = &["feature", "new", "Export"][..];
        let plan = &["plan", "setup"][..];
        let cases = [
            // links to a file, to a directory, and to nothing yet
            (init, "outside/file", SPEC_TEMPLATE),
            (init, "outside/file", "project/.specify/specknit.json"),
            (init, "outside", "project/.claude"),
            (init, "outside", "project/.claude/skills/specknit-plan"),
            (init, "outside", "project/.specify"),
            (
                init,
                "outside/new",
                "project/.specify/memory/constitution.md",
            ),
            (new, "outside/file", FEATURE_JSON),
            (new, "outside/new", FEATURE_JSON),
            (new, "outside/new", "project/.specify/feature.lock"),
            (new, "outside", "project/specs"),
            (new, "outside", "project/.specify"),
            (plan, "outside/new", "project/specs/001-login/plan.md"),
        ];
        for (args, to, at) in cases {
            let sandbox = project_and_outside();
            link(&sandbox, to, at);
            let before = snapshot(sandbox.path());
            let result = run(&sandbox, args);
            assert!(
                result.assert_code(2).stderr().contains("link"),
                "{at}: {result}"
            );
            assert!(snapshot(sandbox.path()) == before, "{at}: {result}");
        }

        // `tasks setup` needs a plan first
        let sandbox = project_and_outside();
        run(&sandbox, plan).assert_code(0);
        link(&sandbox, "outside/new", "project/specs/001-login/tasks.md");
        run(&sandbox, &["tasks", "setup"]).assert_code(2);
        assert!(!sandbox.path().join("outside/new").exists());
    }

    #[test]
    fn is_refused_by_the_commands_that_create_a_document() {
        for (args, at) in [
            (&["edges", "setup"][..], "specs/001-login/edges.md"),
            (&["scenarios", "setup"], "specs/001-login/scenarios.md"),
            (&["stack", "setup"], ".specify/memory"),
            (&["adr", "new", "Use a queue"], ".specify/memory/adr"),
            (&["extract", "setup"], ".specify/extraction"),
        ] {
            let sandbox = project_and_outside();
            let to = match at.ends_with(".md") {
                true => "outside/new",
                false => "outside",
            };
            link(&sandbox, to, &format!("project/{at}"));
            let before = snapshot(&sandbox.path().join("outside"));
            let result = run(&sandbox, args);
            assert!(
                result.assert_code(2).stderr().contains("link"),
                "{at}: {result}"
            );
            let after = snapshot(&sandbox.path().join("outside"));
            assert!(after == before, "{at}: {result}");
        }
    }

    /// `project/` in a repository with a commit, and what a run left there.
    fn committed() -> Sandbox {
        let sandbox = project_and_outside();
        let git = |args: &[&str]| {
            let user = ["-c", "user.name=Test", "-c", "user.email=test@example.com"];
            let all = [&["-C", "project"], &user[..], args].concat();
            sandbox.run_program("git", &all).assert_code(0);
        };
        git(&["init", "--quiet"]);
        git(&["add", "--all"]);
        // Maintenance goes on in the background and would change .git between snapshots.
        git(&[
            "-c",
            "maintenance.auto=false",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--quiet",
            "-m",
            "all",
        ]);
        // more than are kept, so that the next run removes some
        for number in 0..30 {
            sandbox.write(format!("outside/{number}.json"), "{}");
            sandbox.write(format!("outside/runs/{number}.json"), "{}");
        }
        sandbox
    }

    #[test]
    fn is_refused_by_fingerprint() {
        let command = ["fingerprint", "--run-id", "one"];
        for (to, at) in [
            ("outside", "project/.specknit"),
            ("outside/new", "project/.specknit"),
            ("outside", "project/.specknit/runs"),
            ("outside/new", "project/.specknit/runs"),
            ("outside/new", "project/.specknit/runs/one.json"),
            ("outside/new", "project/.specknit/.gitignore"),
        ] {
            let sandbox = committed();
            link(&sandbox, to, at);
            let before = snapshot(sandbox.path());
            let result = run(&sandbox, &command);
            assert!(
                result.assert_code(2).stderr().contains("link"),
                "{to} at {at}: {result}"
            );
            assert!(snapshot(sandbox.path()) == before, "{to} at {at}: {result}");
        }

        // An old run that is a link goes away, and the file behind it stays.
        let sandbox = committed();
        for number in 0..30 {
            let at = format!("project/.specknit/runs/{number}.json");
            link(&sandbox, format!("outside/{number}.json"), &at);
        }
        let before = snapshot(&sandbox.path().join("outside"));
        run(&sandbox, &command).assert_code(0);
        assert!(snapshot(&sandbox.path().join("outside")) == before);
        let runs = fs::read_dir(sandbox.path().join("project/.specknit/runs"));
        assert_eq!(runs.unwrap().count(), 20);
    }

    #[test]
    fn is_refused_when_auto_removes_the_copies_of_the_last_run() {
        let sandbox = committed();
        sandbox.write(
            "project/specs/001-login/tasks.md",
            "# Tasks\n\n- [ ] T001 Write docs/a.txt\n",
        );
        sandbox.write(
            "project/specs/001-login/spec.md",
            "# Login\n\n`req:login/fr-001#1`\n\nIt opens.\n\nNeeds: impl\n",
        );
        sandbox.write("project/specs/001-login/plan.md", "# Plan\n");
        run(&sandbox, &["auto", "start"]).assert_code(0);
        link(&sandbox, "outside", "project/.specify/auto/001-login/files");
        let before = snapshot(&sandbox.path().join("outside"));
        let result = run(&sandbox, &["auto", "start", "--discard"]);
        assert!(result.assert_code(2).stderr().contains("link"), "{result}");
        assert!(snapshot(&sandbox.path().join("outside")) == before);
    }
}

#[test]
fn links_inside_the_project_are_followed_and_kept() {
    let sandbox = project_and_outside();
    link(&sandbox, "project/shared", "project/.claude/skills");
    fs::create_dir(sandbox.path().join("project/shared")).unwrap();
    run(&sandbox, &["init"]).assert_code(0);
    assert!(
        sandbox
            .path()
            .join("project/shared/specknit-plan/SKILL.md")
            .is_file()
    );
    assert!(sandbox.path().join("project/.claude/skills").is_symlink());
}

#[test]
fn a_link_that_init_does_not_write_to_is_no_problem() {
    let sandbox = project_and_outside();
    link(
        &sandbox,
        "outside/file",
        "project/.specify/memory/constitution.md",
    );
    run(&sandbox, &["init", "--force"]).assert_code(0);
    assert_eq!(sandbox.read("outside/file"), "theirs");
}

/// The user names this directory, so a link to it is what they want.
#[test]
fn init_follows_a_link_that_is_the_project_directory_itself() {
    let sandbox = project_and_outside();
    link(&sandbox, "outside", "link");
    sandbox.run(&["init", "link"]).assert_code(0);
    assert!(sandbox.path().join("outside/.specify").is_dir());
}

// [test:core/fr-029#1]
#[test]
fn a_write_that_fails_leaves_the_old_state() {
    // no file may grow beyond 0 bytes, as on a full disk
    let run_on_a_full_disk = |sandbox: &Sandbox, args: &str| {
        let binary = env!("CARGO_BIN_EXE_specknit");
        let script = format!("cd project; trap '' XFSZ; ulimit -f 0; exec '{binary}' {args}");
        sandbox.run_program("sh", &["-c", &script])
    };
    for args in ["init --force", "feature new Export", "plan setup"] {
        let sandbox = project_and_outside();
        sandbox.write(SPEC_TEMPLATE, "[FEATURE NAME] mine");
        let before = snapshot(sandbox.path());
        let result = run_on_a_full_disk(&sandbox, args);
        let message = result.assert_code(2).stderr();
        assert!(message.starts_with("error: cannot "), "{result}");
        assert!(snapshot(sandbox.path()) == before, "{result}");

        // nothing is in the way of a second attempt
        let args: Vec<&str> = args.split(' ').collect();
        run(&sandbox, &args).assert_code(0);
    }
}

/// Another name of the old file shows whether it was replaced or rewritten.
#[test]
fn files_are_replaced_and_not_rewritten() {
    let sandbox = project_and_outside();
    sandbox.write(SPEC_TEMPLATE, "mine");
    let template = sandbox.path().join(SPEC_TEMPLATE);
    fs::set_permissions(&template, fs::Permissions::from_mode(0o640)).unwrap();
    fs::hard_link(&template, sandbox.path().join("outside/old")).unwrap();
    run(&sandbox, &["init", "--force"]).assert_code(0);
    assert_eq!(sandbox.read("outside/old"), "mine");
    assert_ne!(sandbox.read(SPEC_TEMPLATE), "mine");
    let mode = |path: &str| {
        let metadata = fs::metadata(sandbox.path().join(path)).unwrap();
        metadata.permissions().mode() & 0o777
    };
    assert_eq!(mode(SPEC_TEMPLATE), 0o640);

    // new files and directories get the usual permissions
    fs::create_dir(sandbox.path().join("usual")).unwrap();
    sandbox.write("usual/file", "");
    assert_eq!(mode("project/specs/001-login"), mode("usual"));
    assert_eq!(mode("project/specs/001-login/spec.md"), mode("usual/file"));
    assert_eq!(mode(FEATURE_JSON), mode("usual/file"));
}

#[test]
fn a_read_only_file_is_not_replaced() {
    let sandbox = project_and_outside();
    sandbox.write(SPEC_TEMPLATE, "mine");
    let template = sandbox.path().join(SPEC_TEMPLATE);
    fs::set_permissions(&template, fs::Permissions::from_mode(0o444)).unwrap();
    let result = run(&sandbox, &["init", "--force"]);
    assert!(
        result.assert_code(2).stderr().contains("read-only"),
        "{result}"
    );
    assert_eq!(sandbox.read(SPEC_TEMPLATE), "mine");
}

#[test]
fn a_directory_in_the_place_of_a_document_is_refused() {
    let sandbox = project_and_outside();
    fs::create_dir(sandbox.path().join("project/specs/001-login/plan.md")).unwrap();
    let result = run(&sandbox, &["plan", "setup"]);
    let message = result.assert_code(2).stderr();
    assert!(
        message.contains("plan.md exists and is not a file"),
        "{result}"
    );
}

// [test:core/fr-030#1]
#[test]
fn unusable_input_is_named_with_its_file() {
    let binary = b"\xff\xfe".as_slice();
    let status = &["feature", "status"][..];
    let verify = &["verify", "--results", "run.xml"][..];
    let cases = [
        (status, ".specify/feature.json", b"{".as_slice()),
        (
            status,
            ".specify/feature.json",
            b"{\"feature_directory\": 1}",
        ),
        (status, ".specify/feature.json", binary),
        (status, "specs/001-login/spec.md", binary),
        (&["init"], ".specify/specknit.json", b"<<<<<<< HEAD"),
        (
            &["feature", "new", "x"],
            ".specify/templates/spec-template.md",
            binary,
        ),
        (verify, "run.xml", b""),
        (verify, "run.xml", binary),
        (verify, "run.xml", b"<html/>"),
        (verify, "run.xml", b"<testsuites timestamp=\"yesterday\"/>"),
        (
            verify,
            "run.xml",
            b"<!DOCTYPE a [<!ENTITY b \"c\">]><testsuites/>",
        ),
    ];
    for (args, file, content) in cases {
        let sandbox = project_and_outside();
        sandbox.write("project/Cargo.toml", "[package]\nname = \"app\"\n");
        sandbox.write("project/src/lib.rs", "");
        sandbox.write(format!("project/{file}"), content);
        let result = run(&sandbox, args);
        let message = result.assert_code(2).stderr();
        assert!(message.starts_with("error: "), "{result}");
        assert!(message.contains(file), "{result}");
        assert_eq!(result.stdout(), "", "{result}");
    }

    // a variable that is set but unusable is not the same as one that is not set
    let sandbox = project_and_outside();
    let script = format!(
        "cd project; SPECIFY_FEATURE_DIRECTORY=$(printf '\\377') exec '{}' feature status",
        env!("CARGO_BIN_EXE_specknit")
    );
    let result = sandbox.run_program("sh", &["-c", &script]);
    let message = result.assert_code(2).stderr();
    assert!(message.contains("SPECIFY_FEATURE_DIRECTORY"), "{result}");
}
