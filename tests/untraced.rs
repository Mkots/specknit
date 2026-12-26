//! `specknit untraced`: files that lead to no requirement.

mod common;

use common::example::{commit, git};
use common::{Sandbox, field, tag};
use serde_json::{Value, json};

const SPEC: &str = "specs/001-app/spec.md";
const LINKED: &str = "src/linked.rs";
const LEGACY: &str = "src/legacy.rs";

fn requirement(number: usize) -> String {
    format!(
        "#### FR-00{number}: Rule\n\n`req:app/fr-00{number}#1`\n\nA rule.\n\nNeeds: impl, test\n\n"
    )
}

/// A linked file and a legacy one without a tag.
fn project() -> Sandbox {
    let project = Sandbox::new();
    project.write(SPEC, requirement(1) + &requirement(2));
    project.write(LINKED, tag("impl:app/fr-001#1"));
    project.write("src/other.rs", tag("impl:app/fr-002#1"));
    project.write(LEGACY, "fn helper() {}\n");
    project
}

/// The same, committed as `main`, with the branch `work` for changes.
fn repository() -> Sandbox {
    let project = project();
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);
    git(&project, &["switch", "--quiet", "--create", "work"]);
    project
}

#[track_caller]
fn report(project: &Sandbox, code: i32, args: &[&str]) -> Value {
    let args = [&["untraced", "--json"], args].concat();
    project.run(&args).assert_code(code).json()
}

#[track_caller]
fn gaps(project: &Sandbox, args: &[&str]) -> Vec<String> {
    let report = report(project, 0, args);
    let files = field(&report["gaps"], "file").into_iter();
    files.map(str::to_string).collect()
}

// [test:untraced/fr-001#2]
mod the_gaps {
    use super::*;

    #[test]
    fn are_untagged_or_unlinked() {
        let project = project();
        project.write(
            "tests/typo.rs",
            "\n".to_string() + &tag("test:app/fr-009#1"),
        );
        let report = report(&project, 0, &[]);
        assert_eq!(
            report["gaps"],
            json!([
                {"file": LEGACY, "kind": "untagged", "tags": []},
                {"file": "tests/typo.rs", "kind": "unlinked",
                 "tags": [{"id": "test:app/fr-009#1", "line": 2}]},
            ])
        );
        assert_eq!(
            (&report["inspected"], &report["linked"]),
            (&json!(4), &json!(2))
        );
    }

    /// flashtrace reads them since 0.16.
    #[test]
    fn include_astro_files() {
        let project = project();
        project.write("src/Page.astro", "<h1>Page</h1>\n");
        assert_eq!(gaps(&project, &[]), ["src/Page.astro", LEGACY]);
        let linked = tag("impl:app/fr-002#1");
        project.write(
            "src/Page.astro",
            format!("---\n{linked}---\n\n<h1>Page</h1>\n"),
        );
        project.write("src/other.rs", "");
        assert_eq!(gaps(&project, &[]), [LEGACY, "src/other.rs"]);
    }

    #[test]
    fn do_not_include_a_file_with_one_link() {
        let project = project();
        // One tag is outdated and the other one fits nothing: that is for the trace.
        project.write(LINKED, tag("impl:app/fr-001#7") + &tag("impl:app/gone#1"));
        assert_eq!(gaps(&project, &[]), [LEGACY]);
        project.run(&["trace"]).assert_code(1);
    }

    #[test]
    fn are_no_documents() {
        let project = project();
        for file in [
            "README.md",
            "specs/001-app/contracts/api.yaml",
            ".specify/x.toml",
            ".claude/hook.sh",
        ] {
            project.write(file, "text\n");
        }
        project.write("specknit.toml", "[lint]\n");
        assert_eq!(gaps(&project, &[]), [LEGACY]);
    }

    #[test]
    fn can_be_limited_to_paths() {
        let project = project();
        project.write("specknit.toml", "");
        project.write(".specknitignore", "/specknit.toml\n");
        project.write("tests/helper.rs", "");
        project.write("src-old/a.rs", "");
        assert_eq!(gaps(&project, &["--path", "src/"]), [LEGACY]);
        let both = ["--path", "tests/helper.rs", "--path", "src"];
        assert_eq!(gaps(&project, &both), [LEGACY, "tests/helper.rs"]);
        let result = project.run_in("src", &["untraced", "--json", "--path", "."]);
        assert_eq!(field(&result.json()["gaps"], "file"), [LEGACY]);
        for path in ["gone", ".."] {
            project.run(&["untraced", "--path", path]).assert_code(2);
        }
        let result = project.run(&["untraced", "--path", "specs"]);
        assert!(
            result.stdout().contains("No file was inspected."),
            "{result}"
        );
    }
}

// [test:untraced/fr-002#1]
mod the_filter {
    use super::*;

    #[test]
    fn excludes_and_restores_like_git() {
        let project = project();
        for file in [
            "src/a.generated.ts",
            "src/checkout.generated.ts",
            "tests/common/mod.rs",
            "tests/common/deep/keep.rs",
            "src/tests/common/mod.rs",
        ] {
            project.write(file, "");
        }
        project.write(
            ".specknitignore",
            "# generated\n**/*.generated.ts\n/tests/common/\n!/src/checkout.generated.ts\n\
             !/tests/common/deep/keep.rs\n",
        );
        // Git cannot restore a file in an excluded directory either.
        let expected = [
            "src/checkout.generated.ts",
            LEGACY,
            "src/tests/common/mod.rs",
        ];
        assert_eq!(gaps(&project, &[]), expected);
        assert_eq!(gaps(&project, &["--path", "tests/common"]), [""; 0]);
    }

    #[test]
    fn cannot_restore_what_flashtrace_does_not_read() {
        let project = project();
        project.write("src/.gitignore", "a.ts\n");
        project.write("src/deep/.ignore", "*.ts\n!c.ts\n");
        for file in ["src/a.ts", "src/deep/b.ts", "src/deep/c.ts"] {
            project.write(file, "");
        }
        project.write(".specknitignore", "legacy.rs\n!*.ts\n");
        assert_eq!(gaps(&project, &[]), ["src/deep/c.ts"]);
    }

    #[test]
    fn is_for_this_report_only() {
        let project = repository();
        let commands: [&[&str]; 4] = [
            &["trace", "--json"],
            &["query", "--file", LINKED, "--json"],
            &["impact", "--file", LINKED, "--json"],
            &["matrix", "--json"],
        ];
        let run = || commands.map(|args| project.run(args).json());
        let before = run();
        project.write(".specknitignore", "*\n");
        assert_eq!(run(), before);
        assert_eq!(report(&project, 0, &["--strict"])["inspected"], 0);
    }

    #[test]
    fn refuses_a_broken_pattern() {
        let project = project();
        project.write(".specknitignore", "# a comment\nsrc/{a\n");
        let result = project.run(&["untraced"]);
        let message = result.assert_code(2).stderr();
        assert!(message.contains(".specknitignore:2: "), "{result}");
        project.run(&["trace"]).assert_code(1);
    }
}

// [test:untraced/fr-003#1]
#[test]
fn what_was_left_out_is_named_on_request() {
    let project = project();
    project.write(".gitignore", "/target/\nsecret.rs\n");
    project.write(".specknitignore", "legacy.*\n");
    for file in [
        "target/debug/a.rs",
        "node_modules/a/b.js",
        "src/secret.rs",
        "src/legacy.json",
        "src/data.json",
        "Makefile",
    ] {
        project.write(file, "");
    }
    let plain = report(&project, 0, &["--strict"]);
    assert_eq!(
        (plain.get("ignored"), plain.get("unsupported")),
        (None, None)
    );

    let report = report(
        &project,
        0,
        &["--strict", "--include-unsupported", "--show-ignored"],
    );
    assert_eq!(
        (&report["inspected"], &report["gaps"]),
        (&json!(2), &json!([]))
    );
    let expected = [".gitignore", ".specknitignore", "Makefile", "src/data.json"];
    assert_eq!(field(&report["unsupported"], "path"), expected);
    let reasons = field(&report["unsupported"], "reason");
    assert_eq!(reasons[3], "flashtrace reads no .json files");
    let hidden = "hidden by .gitignore, .ignore or an exclude file of Git";
    let filter = ".specknitignore has legacy.*";
    assert_eq!(
        report["ignored"],
        json!([
            {"path": "node_modules/", "reason": "flashtrace never reads node_modules"},
            {"path": "src/legacy.json", "reason": filter},
            {"path": LEGACY, "reason": filter},
            {"path": "src/secret.rs", "reason": hidden},
            {"path": "target/", "reason": hidden},
        ])
    );
}

/// The second walk has to follow the rules of flashtrace.
#[test]
fn nothing_is_both_traced_and_left_out() {
    for case in ["examples/turborepo", "src"] {
        let project = Sandbox::copy_of(case);
        project.write(".ignore", "*.css\n");
        project.write("a/.gitignore", "*\n!b.rs\n");
        project.write("a/b.rs", "");
        project.write("a/c.rs", "");
        let args = ["--include-unsupported", "--show-ignored"];
        let report = report(&project, 0, &args);
        let root = project.path().to_string_lossy().into_owned();
        let traced = flashtrace::files::collect_files(&[root]).unwrap();
        for list in ["unsupported", "ignored"] {
            for path in field(&report[list], "path") {
                let path = project.path().join(path).to_string_lossy().into_owned();
                assert!(!traced.iter().any(|file| file.starts_with(&path)), "{path}");
            }
        }
        assert!(field(&report["ignored"], "path").contains(&"a/c.rs"));
    }
}

// [test:untraced/fr-004#1]
mod since_a_base {
    use super::*;

    const STRICT: [&str; 3] = ["--strict", "--base", "main"];

    /// The example of issue 50.
    #[test]
    fn only_added_gaps_count() {
        let project = repository();
        assert_eq!(report(&project, 0, &STRICT)["already_untraced"], 1);
        project.write(LEGACY, "fn helper() { /* edited */ }\n");
        project.write("src/new.rs", "");
        project.write(SPEC, requirement(2));
        let found = report(&project, 1, &STRICT);
        assert_eq!(field(&found["gaps"], "file"), [LINKED, "src/new.rs"]);
        assert_eq!(field(&found["gaps"], "cause"), ["lost-link", "new"]);
        assert_eq!(found["already_untraced"], 1);

        project.write(SPEC, requirement(1) + &requirement(2));
        project.write("src/new.rs", tag("test:app/fr-001#1"));
        assert_eq!(report(&project, 0, &STRICT)["gaps"], json!([]));
        assert_eq!(gaps(&project, &[]), [LEGACY]);
    }

    #[test]
    fn staged_untracked_and_committed_files_count_and_deleted_ones_do_not() {
        let project = repository();
        project.write("src/committed.rs", "");
        commit(&project);
        project.write("src/staged.rs", "");
        git(&project, &["add", "src/staged.rs"]);
        project.write("src/untracked.rs", "");
        std::fs::remove_file(project.path().join(LEGACY)).unwrap();
        let expected = ["src/committed.rs", "src/staged.rs", "src/untracked.rs"];
        assert_eq!(gaps(&project, &["--base", "main"]), expected);
        // A shorter filter is no change of the files.
        let project = project_with_filter();
        project.write(".specknitignore", "");
        assert_eq!(gaps(&project, &["--base", "main"]), [""; 0]);
    }

    fn project_with_filter() -> Sandbox {
        let project = project();
        project.write(".specknitignore", "legacy.rs\n");
        git(&project, &["init", "--quiet", "--initial-branch=main"]);
        commit(&project);
        project
    }

    #[test]
    fn a_missing_base_is_an_error() {
        let project = repository();
        let result = project.run(&["untraced", "--base", "origin/gone"]);
        let message = result.assert_code(2).stderr();
        assert!(message.contains("git fetch origin gone"), "{result}");
        super::project()
            .run(&["untraced", "--base", "main"])
            .assert_code(2);
    }
}

// [test:untraced/fr-005#1]
#[test]
fn gaps_fail_only_if_the_project_or_the_user_asks_for_it() {
    let project = project();
    project.run(&["untraced"]).assert_code(0);
    project.run(&["untraced", "--strict"]).assert_code(1);
    project.write("specknit.toml", "[profiles.ci.untraced]\nstrict = true\n");
    project.run(&["untraced"]).assert_code(0);
    project.run(&["--profile", "ci", "untraced"]).assert_code(1);
    let shared = "[untraced]\nstrict = true\n[profiles.local.untraced]\nstrict = false\n";
    project.write("specknit.toml", shared);
    project.run(&["untraced"]).assert_code(0);
    project.run(&["untraced", "--strict"]).assert_code(1);
    let check = project.run(&["--profile", "ci", "check"]);
    assert!(check.stdout().contains("untraced.strict = true"), "{check}");
    project.write("specknit.toml", "[untraced]\nstrikt = true\n");
    project.run(&["untraced"]).assert_code(2);
}

// [test:untraced/fr-006#1]
mod the_reports {
    use super::*;

    const HTML: &str = "report.html";

    #[test]
    fn have_the_same_files() {
        let project = project();
        project.write("src/<b>.rs", tag("impl:app/gone#1"));
        let env = [
            ("GITHUB_STEP_SUMMARY", "summary.md"),
            ("GITHUB_OUTPUT", "out.txt"),
        ];
        let args = ["untraced", "--github-actions", "--html-report", HTML];
        // The second run does not find the report of the first one.
        for _ in 0..2 {
            let result = project.run_with_env(&args, &env);
            let text = result.assert_code(0).stdout();
            for part in [
                "Files without a tag\n  src/legacy.rs\n",
                "Files whose tags fit no requirement\n  src/<b>.rs\n    • impl:app/gone#1  line 1\n",
                "  inspected         4\n  linked            2\n  untagged          1\n  unlinked          1\n",
                "This is advice.",
            ] {
                assert!(text.contains(part), "{part}\n{result}");
            }
        }
        let summary = project.read("summary.md");
        for part in [
            "- `src/legacy.rs` has no tag\n",
            "- `src/<b>.rs` no requirement for `impl:app/gone#1`\n",
            "do not fail the command",
            "| inspected | linked | untagged | unlinked |",
        ] {
            assert!(summary.contains(part), "{part}\n{summary}");
        }
        assert!(project.read("out.txt").contains("ok=true\noutcome=clean\n"));
        let html = project.read(HTML);
        assert!(html.contains("gaps found, as advice"), "{html}");
        assert!(html.contains("src&#x2f;&lt;b&gt;.rs"), "{html}");
        let ignored = report(&project, 0, &["--show-ignored"]);
        assert_eq!(
            field(&ignored["ignored"], "reason"),
            ["a report of specknit"]
        );
    }

    #[test]
    fn name_a_strict_failure_and_the_change() {
        let project = repository();
        project.write("src/new.rs", "");
        let args = [
            "untraced",
            "--strict",
            "--base",
            "main",
            "--html-report",
            HTML,
        ];
        let args = [&args[..], &["--show-ignored", "--include-unsupported"]].concat();
        let result = project.run(&args);
        let text = result.assert_code(1).stdout();
        assert!(text.contains("  src/new.rs  new file\n"), "{result}");
        assert!(text.ends_with("not ok\n"), "{result}");
        let html = project.read(HTML);
        for part in ["defects found", "<td>new file</td>", "already untraced"] {
            assert!(html.contains(part), "{part}\n{html}");
        }
    }

    #[test]
    fn are_the_same_in_every_directory() {
        let project = project();
        let args = ["untraced", "--json", "--show-ignored"];
        let there = project.run_in("src", &args);
        // Without a marker, the root would be the directory itself.
        project.write("specknit.toml", "");
        assert_ne!(there.json(), project.run(&args).json());
        assert_eq!(
            project.run_in("src", &args).json(),
            project.run(&args).json()
        );
    }
}
