//! `--github-actions` and `--html-report` of `lint`, `trace` and `verify`.

mod common;

use common::{CliResult, Sandbox};

const COMMANDS: [&str; 3] = ["lint", "trace", "verify"];
const SPEC: &str = "specs/001-app/spec.md";
const RESULTS: &str = "target/nextest/default/junit.xml";
const SUMMARY: &str = "summary.txt";
const OUTPUTS: &str = "outputs.txt";

/// A package with one requirement that has code and a test. All three
/// commands are clean.
fn clean() -> Sandbox {
    let project = Sandbox::new();
    project.write(
        "Cargo.toml",
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    project.write(SPEC, "`req:app/fr-001#1`\n\nNeeds: impl, test\n");
    // written out whole, the tags would be items of this repository
    let tag = |kind| format!("// [{kind}:app/fr-001#1]\n");
    project.write("src/lib.rs", tag("impl"));
    let test = tag("test") + "#[test]\nfn works() {}\n";
    project.write("tests/it.rs", test);
    results(&project, "");
    project
}

/// All three commands find something: a requirement without an ID, one
/// without code, and a failed test.
fn defective() -> Sandbox {
    let project = clean();
    project.write(
        SPEC,
        "- **FR-002**: Sign in.\n\n`req:app/fr-001#1`\n\nNeeds: impl, test, impl:app/other\n",
    );
    results(&project, "<failure/>");
    project
}

/// The results of a run of the only test, started after all files were written.
fn results(project: &Sandbox, content: &str) {
    project.write(
        RESULTS,
        format!(
            "<testsuites timestamp=\"2999-01-01T00:00:00Z\"><testsuite name=\"app::it\">\
             <testcase name=\"works\">{content}</testcase></testsuite></testsuites>"
        ),
    );
}

/// Run with both destinations of GitHub Actions.
fn run(project: &Sandbox, args: &[&str]) -> CliResult {
    let env = [("GITHUB_STEP_SUMMARY", SUMMARY), ("GITHUB_OUTPUT", OUTPUTS)];
    project.run_with_env(&[args, &["--github-actions"]].concat(), &env)
}

#[track_caller]
fn assert_contains(text: &str, parts: &[&str]) {
    for part in parts {
        assert!(text.contains(part), "{part} missing in:\n{text}");
    }
}

// [test:reports/fr-001#1]
mod the_run_summary {
    use super::*;

    #[test]
    fn has_a_section_for_each_command() {
        let project = clean();
        for command in COMMANDS {
            run(&project, &[command]).assert_code(0);
        }
        let summary = project.read(SUMMARY);
        let headings: Vec<_> = summary.lines().filter(|l| l.starts_with('#')).collect();
        assert_eq!(
            headings,
            [
                "## ✅ specknit lint: clean",
                "## ✅ specknit trace: clean",
                "## ✅ specknit verify: clean"
            ]
        );
        assert_contains(
            &summary,
            &[
                "| errors | warnings |\n| ---: | ---: |\n| 0 | 0 |\n",
                "| 3 | 3 | 0 | 0 | 0 |\n",
                "| 1 | 1 | 0 | 0 | 0 |\n",
            ],
        );
    }

    #[test]
    fn names_what_needs_attention() {
        let project = defective();
        for command in COMMANDS {
            run(&project, &[command]).assert_code(1);
        }
        assert_contains(
            &project.read(SUMMARY),
            &[
                "## ❌ specknit lint: defects found",
                "- `specs/001-app/spec.md:1` ",
                " (`missing-id`)\n",
                "## ❌ specknit trace: defects found",
                "- `req:app/fr-001#1` at `specs/001-app/spec.md:3`: uncovered: needs impl:app/other",
                "## ❌ specknit verify: defects found",
                "- The trace has defects.",
                "- `test:app/fr-001#1` at `tests/it.rs:1`, needed by `req:app/fr-001#1`: \
                 `app::it works` failed\n",
                "The full report is in the log of this step.",
            ],
        );
    }

    #[test]
    fn gives_the_reason_for_a_tag_without_a_test() {
        let project = clean();
        let code = project.read("tests/it.rs");
        project.write("tests/it.rs", code.lines().next().unwrap());
        run(&project, &["verify"]).assert_code(1);
        let summary = project.read(SUMMARY);
        let entry = summary.lines().find(|line| line.starts_with("- `test:"));
        assert_contains(entry.unwrap(), &["`tests/it.rs:1`", "test"]);
    }

    #[test]
    fn names_the_feature_of_a_limited_trace() {
        let project = clean();
        project.write("specs/002-b/spec.md", "`req:b/fr-001#1`\n\nNeeds: impl\n");
        run(&project, &["trace", "--feature", "app"]).assert_code(0);
        assert_contains(
            &project.read(SUMMARY),
            &[
                "## ✅ specknit trace, feature `app`: clean",
                "defects in other features |\n",
                "| 0 | 1 |\n",
            ],
        );
    }
}

// [test:reports/fr-002#1]
#[test]
fn a_long_summary_is_cut_and_shows_errors_first() {
    let project = Sandbox::new();
    // success criteria without an ID are warnings
    let warnings = (1..=30).map(|n| format!("- **SC-{n:03}**: Fast.\n"));
    let errors = (1..=15).map(|n| format!("- **FR-{n:03}**: Sign in.\n"));
    project.write(SPEC, warnings.chain(errors).collect::<String>());
    let log = run(&project, &["lint"]);
    assert_contains(log.assert_code(1).stdout(), &["15 error(s), 30 warning(s)"]);

    let summary = project.read(SUMMARY);
    let entries: Vec<_> = summary.lines().filter(|l| l.starts_with("- ")).collect();
    assert_eq!(entries.len(), 20, "{summary}");
    let first_warning = entries.iter().position(|line| line.contains("warning: "));
    assert_eq!(first_warning, Some(15), "{summary}");
    assert_contains(
        &summary,
        &["25 more entries are not shown. The full report is in the log of this step."],
    );
}

// [test:reports/fr-003#1]
mod markdown_in_values {
    use super::*;
    use specknit::testing::publish::{code, place, prose};

    #[test]
    fn stays_inside_its_code_span() {
        assert_eq!(code("a::b"), "`a::b`");
        assert_eq!(code("a`b"), "`` a`b ``");
        assert_eq!(code("``a"), "``` ``a ```");
        assert_eq!(code("a\n\n# b"), "`a  # b`");
    }

    #[test]
    fn is_shown_literally_in_prose() {
        assert_eq!(
            prose("<b> [x](y)\n# *z* | `q`"),
            "\\<b\\> \\[x\\](y) \\# \\*z\\* \\| \\`q\\`"
        );
    }

    #[test]
    fn cannot_grow_without_limit() {
        let long = "ä".repeat(10_000);
        assert!(prose(&long).chars().count() < 400);
        assert!(code(&long).chars().count() < 400);
        assert!(place(&long, Some(7)).ends_with("…:7`"));
    }

    #[test]
    #[cfg(unix)]
    fn does_not_break_the_layout_of_the_section() {
        let project = Sandbox::new();
        project.write("a`<h1>\n# b.md", "- `req:app/fr-001#1`\n");
        run(&project, &["lint"]).assert_code(1);
        let summary = project.read(SUMMARY);
        assert_contains(&summary, &["- `` a`<h1> # b.md:1 `` "]);
        assert_eq!(summary.matches("\n# ").count(), 0, "{summary}");
    }
}

// [test:reports/fr-004#1]
mod the_step_outputs {
    use super::*;

    #[test]
    fn name_the_outcome() {
        for (project, code, expected) in [
            (clean(), 0, "ok=true\noutcome=clean\n"),
            (defective(), 1, "ok=false\noutcome=defects\n"),
        ] {
            for command in COMMANDS {
                project.write(OUTPUTS, "");
                run(&project, &[command]).assert_code(code);
                assert_eq!(project.read(OUTPUTS), expected, "{command}");
            }
        }
    }

    #[test]
    fn are_appended_on_a_line_of_their_own() {
        let project = clean();
        for (before, separator) in [("a=1\n", ""), ("a=1", "\n")] {
            project.write(OUTPUTS, before);
            project.write(SUMMARY, before);
            run(&project, &["lint"]).assert_code(0);
            let expected = format!("{before}{separator}ok=true\noutcome=clean\n");
            assert_eq!(project.read(OUTPUTS), expected);
            let expected = format!("{before}{separator}\n## ✅ specknit lint");
            assert!(project.read(SUMMARY).starts_with(&expected));
        }
    }
}

// [test:reports/fr-005#1]
#[test]
fn a_command_that_cannot_run_is_recorded_everywhere() {
    let trace = ["trace", "--feature", "nope"];
    let verify = ["verify", "--results", "missing.xml"];
    for args in [trace, verify] {
        let project = clean();
        project.write("report.html", "a clean report of an earlier run");
        let result = run(
            &project,
            &[&args[..], &["--html-report", "report.html"]].concat(),
        );
        assert_eq!(result.assert_code(2).stdout(), "");
        assert!(result.stderr().starts_with("error: "), "{result}");
        assert_eq!(project.read(OUTPUTS), "ok=false\noutcome=error\n");
        assert_contains(
            &project.read(SUMMARY),
            &[
                &format!("## ⚠️ specknit {}: could not run", args[0]),
                "See the log of this step.",
            ],
        );
        let html = project.read("report.html");
        assert_contains(&html, &["could not run", args[2]]);
        assert!(!html.contains("earlier run"), "{html}");
    }
}

// [test:reports/fr-006#1]
mod an_unwritable_destination {
    use super::*;

    /// Run with all three destinations, one of which is a directory.
    fn run_with_broken(project: &Sandbox, broken: &str, args: &[&str]) -> CliResult {
        std::fs::create_dir(project.path().join(broken)).unwrap();
        run(project, &[args, &["--html-report", "report.html"]].concat())
    }

    #[test]
    fn turns_a_clean_result_into_an_error_and_leaves_the_others() {
        for broken in [SUMMARY, OUTPUTS, "report.html"] {
            let project = clean();
            let result = run_with_broken(&project, broken, &["lint"]);
            assert_eq!(result.assert_code(2).stdout(), "ok\n");
            assert_contains(result.stderr(), &["error: cannot write", broken]);
            if broken != SUMMARY {
                assert_contains(&project.read(SUMMARY), &["specknit lint: clean"]);
            }
            if broken != OUTPUTS {
                assert_eq!(project.read(OUTPUTS), "ok=false\noutcome=error\n");
            }
            if broken != "report.html" {
                assert_contains(&project.read("report.html"), &["specknit lint"]);
            }
        }
    }

    #[test]
    fn is_mentioned_in_the_summary_when_it_is_the_html_report() {
        let project = clean();
        run_with_broken(&project, "report.html", &["lint"]);
        assert_contains(&project.read(SUMMARY), &["⚠️ cannot write"]);
    }

    #[test]
    fn keeps_the_exit_code_of_defects_and_errors() {
        let project = defective();
        let result = run_with_broken(&project, SUMMARY, &["trace"]);
        assert_contains(result.assert_code(1).stderr(), &["cannot write"]);
        assert_eq!(project.read(OUTPUTS), "ok=false\noutcome=defects\n");

        let project = clean();
        let result = run_with_broken(&project, SUMMARY, &["trace", "--feature", "nope"]);
        assert_contains(
            result.assert_code(2).stderr(),
            &["cannot write", "unknown feature"],
        );
    }
}

// [test:reports/fr-007#2]
mod what_is_printed {
    use super::*;

    #[test]
    fn does_not_depend_on_the_options() {
        for project in [clean(), defective()] {
            for command in COMMANDS {
                for format in [&[][..], &["--json"]] {
                    let args = [&[command], format].concat();
                    let plain = project.run(&args);
                    let published = run(
                        &project,
                        &[&args[..], &["--html-report", "r.html"]].concat(),
                    );
                    // the next command would count one more file
                    std::fs::remove_file(project.path().join("r.html")).unwrap();
                    assert_eq!(published.stdout(), plain.stdout());
                    assert_eq!(published.code(), plain.code());
                }
            }
        }
    }

    #[test]
    fn is_all_there_is_without_the_option() {
        let project = clean();
        let env = [("GITHUB_STEP_SUMMARY", SUMMARY), ("GITHUB_OUTPUT", OUTPUTS)];
        for command in COMMANDS {
            project.run_with_env(&[command], &env).assert_code(0);
        }
        for file in [SUMMARY, OUTPUTS] {
            assert!(!project.path().join(file).exists(), "{file}");
        }
    }

    #[test]
    fn needs_no_destination() {
        for (env, written, skipped) in [
            (
                &[("GITHUB_STEP_SUMMARY", SUMMARY)][..],
                Some(SUMMARY),
                OUTPUTS,
            ),
            (&[("GITHUB_OUTPUT", OUTPUTS)], Some(OUTPUTS), SUMMARY),
            (&[("GITHUB_OUTPUT", "")], None, OUTPUTS),
            (&[], None, SUMMARY),
        ] {
            let project = clean();
            let result = project.run_with_env(&["lint", "--github-actions"], env);
            assert_eq!(result.assert_code(0).stderr(), "");
            assert!(!project.path().join(skipped).exists(), "{env:?}");
            if let Some(file) = written {
                assert!(!project.read(file).is_empty());
            }
        }
    }
}

// [test:reports/fr-008#1]
mod the_html_report {
    use super::*;

    fn html(project: &Sandbox, args: &[&str], code: i32) -> String {
        let args = [args, &["--html-report", "report.html"]].concat();
        project.run(&args).assert_code(code);
        // MiniJinja escapes slashes too
        project.read("report.html").replace("&#x2f;", "/")
    }

    #[test]
    fn has_the_same_layout_for_each_command_and_no_other_files() {
        for (project, code, label) in [(clean(), 0, "clean"), (defective(), 1, "defects found")] {
            for command in COMMANDS {
                let html = html(&project, &[command], code);
                assert_contains(
                    &html,
                    &[
                        "<!doctype html>",
                        &format!("<title>specknit {command}: {label}</title>"),
                        &format!("<h1>specknit {command}</h1>"),
                        "<style>",
                        "<dl>",
                        "</html>",
                    ],
                );
                for link in ["src=", "href=", "url(", "@import"] {
                    assert!(!html.contains(link), "{link} in {html}");
                }
            }
        }
    }

    #[test]
    fn has_all_findings_of_lint() {
        let project = Sandbox::new();
        let spec = (1..=50).map(|n| format!("- **FR-{n:03}**: Sign in.\n"));
        project.write(SPEC, spec.collect::<String>());
        let html = html(&project, &["lint"], 1);
        assert_eq!(html.matches("<code>missing-id</code>").count(), 50);
        assert_contains(&html, &["<code>specs/001-app/spec.md:50</code>"]);
    }

    #[test]
    fn has_all_items_of_the_trace() {
        let project = defective();
        // an outdated forwarding is a problem, not a defect of an item
        project.write(
            "specs/001-app/plan.md",
            "`dsn:app/a#1`\n\n`[req:app/fr-001#7 --> dsn:app/a#1]`\n",
        );
        assert_contains(
            &html(&project, &["trace"], 1),
            &[
                "<h2>Problems</h2>",
                "<h2>Defective items</h2>",
                "uncovered: needs impl:app/other",
                "<h2>Other items</h2>",
                "<code>test:app/fr-001#1</code>",
                "<code>tests/it.rs:1</code>",
            ],
        );
        let html = html(&project, &["trace", "--feature", "app"], 1);
        assert_contains(&html, &["<h1>specknit trace, feature app</h1>"]);
    }

    #[test]
    fn has_all_tags_of_verify() {
        assert_contains(
            &html(&defective(), &["verify"], 1),
            &[
                "The trace has defects.",
                "<h2>Unverified tags</h2>",
                "<code>req:app/fr-001#1</code>",
                "<code>app::it works</code> <span class=\"failed\">failed</span>",
            ],
        );
        let html = html(&clean(), &["verify"], 0);
        assert_contains(&html, &["<h2>Verified tags</h2>", "class=\"passed\""]);
    }
}

// [test:reports/fr-009#1]
#[test]
fn html_in_values_is_shown_as_text() {
    let project = clean();
    let spec = project.read(SPEC);
    project.write(
        SPEC,
        format!("### <script>alert(1)</script> & \"co\"\n\n{spec}"),
    );
    let args = ["trace", "--html-report", "report.html"];
    project.run(&args).assert_code(0);
    let html = project.read("report.html");
    assert_contains(
        &html,
        &["&lt;script&gt;alert(1)&lt;", "&amp; &quot;co&quot;"],
    );
    assert!(!html.contains("<script"), "{html}");

    let args = ["trace", "--feature", "<b>", "--html-report", "report.html"];
    project.run(&args).assert_code(2);
    let html = project.read("report.html");
    assert_contains(&html, &["&lt;b&gt;"]);
    assert!(!html.contains("<b>"), "{html}");
}

// [test:reports/fr-010#1]
#[test]
fn a_report_inside_the_project_is_not_a_source() {
    let project = clean();
    // a title that would be a tag if the report had it in a comment
    let spec = project.read(SPEC);
    let title = format!("<!-- [{}:app/fr-009#1] -->", "impl");
    project.write(SPEC, format!("### Sign in {title}\n\n{spec}"));
    let before = project.run(&["trace", "--json"]).json();
    let started = "2999-01-01T00:00:00Z";
    project.write(RESULTS, project.read(RESULTS).replace(started, &now()));

    // every report is newer than the test run
    for command in ["trace", "verify", "verify"] {
        let file = format!("{command}.html");
        project
            .run(&[command, "--html-report", &file])
            .assert_code(0);
    }
    assert_eq!(project.run(&["trace", "--json"]).json(), before);

    // any other page is
    project.write("page.html", "<!doctype html>\n<html lang=\"en\">\n");
    let result = project.run(&["verify"]);
    assert_contains(result.assert_code(2).stderr(), &["page.html"]);
}

/// The current time as nextest writes it.
fn now() -> String {
    std::thread::sleep(std::time::Duration::from_millis(20));
    let now = jiff::Timestamp::now().to_string();
    std::thread::sleep(std::time::Duration::from_millis(20));
    now
}
