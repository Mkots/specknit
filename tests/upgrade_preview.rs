//! `specknit init --dry-run` and `--diff`.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use common::{Sandbox, outdated_file};

const PLAN: &str = ".claude/skills/specknit-plan/SKILL.md";
const TASKS: &str = ".claude/skills/specknit-tasks/SKILL.md";
const SPEC: &str = ".specify/templates/spec-template.md";
const CONSTITUTION: &str = ".specify/memory/constitution.md";
const OWN: &str = ".claude/skills/own/SKILL.md";

/// Everything below a directory, with the time of the last change.
fn state(dir: &Path) -> BTreeMap<PathBuf, (Vec<u8>, std::time::SystemTime)> {
    let mut found = BTreeMap::new();
    let mut directories = vec![dir.to_path_buf()];
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(&directory).unwrap() {
            let path = entry.unwrap().path();
            let content = if path.is_dir() {
                directories.push(path.clone());
                Vec::new()
            } else {
                std::fs::read(&path).unwrap()
            };
            let changed = path.metadata().unwrap().modified().unwrap();
            found.insert(path, (content, changed));
        }
    }
    found
}

/// A project with an old skill, an edited one, one of its own, a missing
/// template and a constitution.
fn project() -> Sandbox {
    let project = Sandbox::initialized();
    outdated_file(&project, PLAN, "older plan\n");
    project.write(TASKS, "my tasks\n");
    project.write(OWN, "my skill\n");
    project.write(CONSTITUTION, "our rules\n");
    std::fs::remove_file(project.path().join(SPEC)).unwrap();
    project
}

/// The paths below a title of the preview.
fn listed<'a>(output: &'a str, title: &str) -> Vec<&'a str> {
    let lines = output.lines().skip_while(|line| !line.starts_with(title));
    let paths = lines.skip(1).map_while(|line| line.strip_prefix("  "));
    paths.collect()
}

// [test:upgrade-preview/fr-001#1]
#[test]
fn the_preview_says_what_the_upgrade_does() {
    let project = project();
    let result = project.run(&["init", "--dry-run"]);
    let output = result.assert_code(0).stdout();
    assert_eq!(listed(output, "Would create"), [SPEC]);
    assert_eq!(
        listed(output, "Would update"),
        [PLAN, ".specify/specknit.json"]
    );
    assert_eq!(listed(output, "Would keep"), [TASKS]);
    assert!(listed(output, "Unchanged").contains(&CONSTITUTION));
    assert!(!output.contains("---"), "{output}");

    let before = state(project.path());
    project.run(&["init"]).assert_code(0);
    let after = state(project.path());
    let changed = after.iter().filter(|(path, state)| {
        !path.is_dir() && before.get(*path).map(|state| &state.0) != Some(&state.0)
    });
    let changed: Vec<_> = changed.map(|(path, _)| path.clone()).collect();
    let expected = [PLAN, ".specify/specknit.json", SPEC];
    assert_eq!(changed, expected.map(|path| project.path().join(path)));

    let result = project.run(&["init", "--dry-run", "--force"]);
    assert_eq!(listed(result.stdout(), "Would overwrite"), [TASKS]);
}

// [test:upgrade-preview/fr-002#1]
#[test]
fn differences_include_the_files_that_are_kept() {
    let project = project();
    let result = project.run(&["init", "--diff"]);
    let output = result.assert_code(0).stdout();
    for (path, installed) in [(PLAN, "-older plan"), (TASKS, "-my tasks")] {
        let header = format!("--- installed/{path}\n+++ bundled/{path}\n");
        let (_, diff) = output.split_once(&header).expect(path);
        assert!(diff.contains(&format!("\n{installed}\n+---\n")), "{result}");
    }
    assert_eq!(output.matches("--- installed/").count(), 2, "{result}");

    // Windows line endings are not an edit, and no difference either
    let text = project.read(PLAN);
    let bundled = specknit::testing::scaffold::agent("claude")
        .unwrap()
        .files();
    let bundled = bundled.iter().find(|file| file.path == PLAN).unwrap();
    project.write(PLAN, bundled.content.replace('\n', "\r\n") + "mine\r\n");
    let result = project.run(&["init", "--diff"]);
    assert!(result.stdout().contains("\n-mine"), "{result}");
    assert_eq!(result.stdout().matches("\n-").count(), 4, "{result}");
    assert_ne!(project.read(PLAN), text);
}

// [test:upgrade-preview/fr-003#1]
#[test]
fn a_preview_changes_nothing() {
    let project = project();
    project.write("CLAUDE.md", "mine\n");
    let before = state(project.path());
    for options in [
        &["--dry-run"][..],
        &["--diff"],
        &["--dry-run", "--diff", "--force"],
        &["--diff", "--force", "--claude-md"],
        &["--dry-run", "new/project"],
    ] {
        project.run(&[&["init"], options].concat()).assert_code(0);
        assert!(state(project.path()) == before, "{options:?}");
    }

    // an unreadable manifest and a directory in the way
    project.write(".specify/specknit.json", "{");
    let refused = project.run(&["init", "--dry-run"]);
    let real = project.run(&["init"]);
    assert_eq!(
        refused.assert_code(2).stderr(),
        real.assert_code(2).stderr()
    );
    std::fs::remove_file(project.path().join(".specify/specknit.json")).unwrap();
    std::fs::create_dir(project.path().join(".specify/specknit.json")).unwrap();
    project.run(&["init", "--dry-run"]).assert_code(2);
}

#[cfg(unix)]
#[test]
fn a_preview_refuses_a_link_out_of_the_project() {
    let outside = Sandbox::new();
    let project = Sandbox::new();
    std::os::unix::fs::symlink(outside.path(), project.path().join(".claude")).unwrap();
    let preview = project.run(&["init", "--dry-run"]);
    let real = project.run(&["init"]);
    assert_eq!(
        preview.assert_code(2).stderr(),
        real.assert_code(2).stderr()
    );
    assert!(!project.path().join(".specify").exists());
}

// [test:upgrade-preview/fr-004#1]
#[test]
fn files_of_the_user_are_no_part_of_an_upgrade() {
    let project = project();
    for options in [&["--diff", "--force"][..], &["--force"]] {
        let result = project.run(&[&["init"], options].concat());
        let output = result.assert_code(0).stdout();
        assert!(!output.contains(OWN), "{result}");
        assert!(!output.contains("our rules"), "{result}");
        assert_eq!(project.read(OWN), "my skill\n");
        assert_eq!(project.read(CONSTITUTION), "our rules\n");
    }
}
