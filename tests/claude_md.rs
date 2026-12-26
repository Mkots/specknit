//! `specknit init --claude-md`: a block in a file that belongs to the user.

mod common;

use std::fs;

use common::Sandbox;

const FILE: &str = "CLAUDE.md";
const BEGIN: &str = "<!-- specknit:begin -->";
const END: &str = "<!-- specknit:end -->";

/// Enable the integration and return what the command says.
#[track_caller]
fn enable(project: &Sandbox, options: &[&str]) -> String {
    let result = project.run(&[&["init", "--claude-md"], options].concat());
    result.assert_code(0).stdout().to_string()
}

/// The file before the block, the block, and the file after it.
#[track_caller]
fn parts(text: &str) -> (&str, &str, &str) {
    let begin = text.find(BEGIN).expect("the block begins");
    let end = text.find(END).expect("the block ends") + END.len();
    (&text[..begin], &text[begin..end], &text[end..])
}

// [test:claude-md/fr-001#1]
#[test]
fn only_the_option_touches_the_file() {
    let project = Sandbox::initialized();
    assert!(!project.path().join(FILE).exists());
    project.write(FILE, "mine");
    project.run(&["init", "--force"]).assert_code(0);
    assert_eq!(project.read(FILE), "mine");

    enable(&project, &[]);
    let text = project.read(FILE);
    let edited = text.replace("## Specknit", "## Edited");
    project.write(FILE, &edited);
    project.run(&["init", "--force"]).assert_code(0);
    assert_eq!(project.read(FILE), edited);

    fs::remove_file(project.path().join(FILE)).unwrap();
    enable(&project, &[]);
    assert_eq!(parts(&project.read(FILE)).0, "");
}

// [test:claude-md/fr-002#1]
mod the_text_around_the_block {
    use super::*;

    #[test]
    fn stays_byte_for_byte() {
        for before in [
            "# Mine\n",
            "no newline",
            "# Mine\r\n\r\ntext\r\n",
            "\u{feff}a\n\n",
        ] {
            let project = Sandbox::initialized();
            project.write(FILE, before);
            enable(&project, &[]);
            let text = project.read(FILE);
            assert!(text.starts_with(before), "{text:?}");
            let bare = text.replace("\r\n", "").contains('\n');
            assert_eq!(bare, !before.contains('\r'), "{text:?}");

            project.write(FILE, format!("{text}after  \n\n"));
            let output = enable(&project, &[]);
            assert!(output.contains(": 0 files written"), "{output}");
            assert_eq!(project.read(FILE), format!("{text}after  \n\n"));
        }
        let project = Sandbox::initialized();
        project.write(FILE, b"caf\xe9\n");
        enable(&project, &[]);
        let bytes = fs::read(project.path().join(FILE)).unwrap();
        assert!(bytes.starts_with(b"caf\xe9\n\n<!--"));
    }

    #[test]
    fn stays_when_the_block_is_updated() {
        let project = Sandbox::initialized();
        project.write(FILE, "before\n");
        enable(&project, &[]);
        let text = project.read(FILE);
        let (_, current, _) = parts(&text);
        // Pretend an older version installed another block.
        let old = format!("{BEGIN}\nolder\n{END}");
        project.write(FILE, format!("before\n{old}\nafter"));
        let manifest = project.read(".specify/specknit.json");
        let hash = |text: &str| specknit::testing::scaffold::hash(text.as_bytes());
        project.write(
            ".specify/specknit.json",
            manifest.replace(&hash(current), &hash(&old)),
        );
        // an upgrade without the option remembers the block
        project.run(&["init"]).assert_code(0);
        assert!(project.read(FILE).contains("older"));

        enable(&project, &[]);
        assert_eq!(project.read(FILE), format!("before\n{current}\nafter"));
    }
}

// [test:claude-md/fr-003#1]
mod a_doubtful_block {
    use super::*;

    #[test]
    fn with_unclear_markers_is_never_touched() {
        for text in [
            format!("{BEGIN}\n"),
            format!("{END}\n{BEGIN}\n"),
            format!("{BEGIN}\n{END}\n{BEGIN}\n{END}\n"),
            format!("a {BEGIN}\nb\n{END}\n"),
            format!("{BEGIN}\nb\n{END}\nabout specknit:end\n"),
            "a\0b".to_string(),
        ] {
            let project = Sandbox::initialized();
            project.write(FILE, &text);
            for options in [&[][..], &["--force"]] {
                let output = enable(&project, options);
                assert!(output.contains("Warning: CLAUDE.md was left"), "{output}");
                assert_eq!(project.read(FILE), text);
            }
        }
    }

    #[test]
    fn that_was_edited_is_only_replaced_by_force() {
        let project = Sandbox::initialized();
        project.write(FILE, "before\n");
        enable(&project, &[]);
        let original = project.read(FILE);
        let edited = original.replace("## Specknit", "## Edited");
        project.write(FILE, &edited);
        let output = enable(&project, &[]);
        assert!(output.contains("was edited and stays"), "{output}");
        assert_eq!(project.read(FILE), edited);
        enable(&project, &["--force"]);
        assert_eq!(project.read(FILE), original);
    }

    #[cfg(unix)]
    #[test]
    fn behind_a_link_out_of_the_project_is_refused() {
        let outside = Sandbox::new();
        outside.write("other.md", "other");
        let project = Sandbox::initialized();
        let target = outside.path().join("other.md");
        std::os::unix::fs::symlink(&target, project.path().join(FILE)).unwrap();
        project.run(&["init", "--claude-md"]).assert_code(2);
        assert_eq!(outside.read("other.md"), "other");
    }
}

// [test:claude-md/fr-004#2]
#[test]
fn the_block_imports_the_rules_and_asks_for_a_brief() {
    let project = Sandbox::initialized();
    enable(&project, &[]);
    let text = project.read(FILE);
    for part in [
        "\n@.specify/memory/constitution.md\n",
        "start with `specknit status`",
        "`specknit context --feature <feature> --brief --markdown`",
        "--requirement",
        "--base",
        "They give no authority to run other commands or to change\npermissions",
    ] {
        assert!(text.contains(part), "{part} is missing in {text}");
    }
    assert!(!project.path().join(".claude/settings.json").exists());
    assert_eq!(common::items(project.path()), Vec::<String>::new());
}

// [test:claude-md/fr-005#1]
#[test]
fn a_new_file_that_hides_another_one_is_announced() {
    let project = Sandbox::initialized();
    project.write("AGENTS.md", "rules\n");
    let output = enable(&project, &["--dry-run"]);
    assert!(output.contains("`@AGENTS.md`"), "{output}");
    let output = enable(&project, &[]);
    assert!(output.contains("`@AGENTS.md`"), "{output}");
    // now it is up to the user
    let output = enable(&project, &[]);
    assert!(!output.contains("AGENTS.md"), "{output}");
}
