//! Every silent-skip fixture is checked twice: flashtrace must stay silent
//! about it, and the linter must not. If a new flashtrace version starts to
//! report a case itself, the first check fails and the rule can go.

mod common;

use flashtrace::analyze::{analyze, is_clean, summarize};
use flashtrace::parse_markdown::parse_markdown;
use specknit::lint::{LintReport, Rule, Severity, lint};
use specknit::project::Project;

const SPEC: &str = "specs/001-login/spec.md";

/// A requirement that passes both tools apart from its unmet needs.
const VALID: &str = "\
#### FR-001: Password login

`req:login/fr-001#1`

System MUST let users sign in.

Needs: impl, test
";

fn lint_files(files: &[(&str, &str)]) -> LintReport {
    let root = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let path = root.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    lint(&Project::at(root.path())).unwrap()
}

fn rules(report: &LintReport) -> Vec<(Rule, Option<usize>)> {
    let findings = report.findings.iter();
    findings.map(|f| (f.rule, f.line)).collect()
}

/// The number of items flashtrace sees and whether it is satisfied.
fn flashtrace(text: &str) -> (usize, bool) {
    let (mut problems, mut forwards) = (vec![], vec![]);
    let mut items = parse_markdown(SPEC, text, &mut problems, &mut forwards);
    analyze(&mut items, &mut forwards, &mut problems);
    (items.len(), is_clean(&summarize(&items, &problems)))
}

#[track_caller]
fn assert_silent_skip(text: &str, items: usize, rule: Rule, line: usize) {
    assert_eq!(flashtrace(text), (items, true), "flashtrace: {text}");
    let report = lint_files(&[(SPEC, text)]);
    assert_eq!(rules(&report), [(rule, Some(line))], "{text}");
    assert!(!report.ok);
}

#[test]
fn a_valid_spec_is_clean() {
    let report = lint_files(&[(SPEC, VALID)]);
    assert_eq!(rules(&report), []);
    assert!(report.ok);
}

#[test]
fn an_empty_project_is_clean() {
    assert!(lint_files(&[]).ok);
}

#[test]
fn a_missing_root_is_an_error() {
    assert!(lint(&Project::at("does/not/exist")).is_err());
}

// [test:core/fr-004#1]
#[test]
fn malformed_ids() {
    for id in [
        "`req:001-login/fr-001#1`",
        "`req:login/001#1`",
        "`req:login/fr-001`",
        "`req:login/fr-001#v1`",
        "`req:login/fr-001#1.2.3.4`",
        "`req2:login/fr-001#1`",
        "`req:[GROUP]/fr-001#1`",
        "`req:login/fr 001#1`",
    ] {
        let text = VALID.replace("`req:login/fr-001#1`", id);
        assert_silent_skip(&text, 0, Rule::MalformedId, 3);
    }
}

#[test]
fn valid_ids_that_define_nothing() {
    for id in [
        "req:login/fr-001#1",
        "- `req:login/fr-001#1`",
        "**`req:login/fr-001#1`**",
        "``req:login/fr-001#1``",
    ] {
        let text = VALID.replace("`req:login/fr-001#1`", id);
        assert_silent_skip(&text, 0, Rule::MisplacedId, 3);
    }
}

// [test:core/fr-005#1]
#[test]
fn malformed_keywords() {
    for needs in [
        "  Needs: impl, test",
        "\tNeeds: impl, test",
        "- Needs: impl, test",
        "**Needs:** impl, test",
        "**Needs**: impl, test",
        "needs: impl, test",
        "Needs : impl, test",
        "  Needs:\n  - impl",
    ] {
        let text = VALID.replace("Needs: impl, test", needs);
        assert_silent_skip(&text, 1, Rule::MalformedKeyword, 7);
    }
    for line in ["  Covers: feat:auth#1", "**Tags**: security"] {
        let text = format!("{VALID}\n{line}\n");
        assert_eq!(flashtrace(&text), flashtrace(VALID), "{line}");
        let report = lint_files(&[(SPEC, &text)]);
        assert_eq!(
            rules(&report),
            [(Rule::MalformedKeyword, Some(9))],
            "{line}"
        );
    }
}

#[test]
fn empty_keywords() {
    for needs in ["Needs:", "Needs:\n\n- impl\n- test"] {
        let text = VALID.replace("Needs: impl, test", needs);
        assert_silent_skip(&text, 1, Rule::EmptyKeyword, 7);
    }
}

#[test]
fn a_requirement_without_needs() {
    let text = VALID.replace("Needs: impl, test\n", "");
    assert_silent_skip(&text, 1, Rule::MissingNeeds, 3);
}

// [test:core/fr-008#1]
/// The design item takes over the requirement and then asks for nothing, so
/// flashtrace is satisfied without any code or test.
#[test]
fn a_design_item_without_needs() {
    let plan = "\
### Password store

`dsn:login/fr-001#1`

`[req:login/fr-001#1 --> dsn:login/fr-001#1]`
";
    assert_eq!(flashtrace(&format!("{VALID}\n{plan}")), (2, true));
    let report = lint_files(&[(SPEC, VALID), ("specs/001-login/plan.md", plan)]);
    assert_eq!(rules(&report), [(Rule::MissingNeeds, Some(3))]);
    assert_eq!(report.findings[0].file, "specs/001-login/plan.md");
}

// [test:core/fr-007#1]
#[test]
fn requirements_without_an_id() {
    for text in [
        "- **FR-001**: System MUST let users sign in.\n",
        "#### FR-001: Password login\n\nSystem MUST let users sign in.\n",
        "**FR-001**: System MUST let users sign in.\n",
    ] {
        assert_silent_skip(text, 0, Rule::MissingId, 1);
    }
}

/// The requirement above is covered, so the trace is clean while the second
/// one is in nobody's report.
#[test]
fn a_requirement_that_borrows_another_ones_id() {
    for (id, items) in [
        ("- `req:login/fr-001#1`", 1),
        ("req:login/fr-001#1", 1),
        ("`dsn:login/fr-002#1`", 2),
        ("`req:login/fr-003#1`", 2),
    ] {
        for label in ["FR-002", "SC-002"] {
            let text = format!("{VALID}\n#### {label}: Lockout\n\n{id}\n\nNeeds: test\n");
            let report = lint_files(&[(SPEC, &text)]);
            assert_eq!(rules(&report), [(Rule::MissingId, Some(9))], "{text}");
            assert_eq!(report.findings[0].severity, Severity::Error);
            assert_eq!(flashtrace(&text).0, items, "{text}");
        }
    }
}

#[test]
fn a_success_criterion_without_an_id_is_only_a_warning() {
    let report = lint_files(&[(SPEC, "- **SC-001**: Users like it.\n")]);
    assert_eq!(rules(&report), [(Rule::MissingId, Some(1))]);
    assert_eq!(report.findings[0].severity, Severity::Warning);
    assert!(report.ok);
}

#[test]
fn mentions_of_requirements_need_no_id() {
    let text = format!("{VALID}\nSee FR-002 and SC-001.\n\n```\n- **FR-003**: sample\n```\n");
    assert_eq!(rules(&lint_files(&[(SPEC, &text)])), []);
    let tasks = "- [ ] T001 Build FR-001 (`req:login/fr-001#1`)\n- **FR-001**: see spec\n";
    let report = lint_files(&[(SPEC, VALID), ("specs/001-login/tasks.md", tasks)]);
    assert_eq!(rules(&report), []);
}

// [test:core/fr-006#1]
#[test]
fn malformed_forwards() {
    for forward in [
        "[req:001-login/fr-001#1 --> dsn:login/fr-001#1]",
        "[req:login/fr-001 --> dsn:login/fr-001#1]",
        "[req:login/fr-001#1 -> dsn:login/fr-001#1]",
        "req:login/fr-001#1 --> dsn:login/fr-001#1",
        "`[req:login/fr-001#1 --> dsn:login/fr-001#1]",
    ] {
        assert_silent_skip(&format!("{forward}\n"), 0, Rule::MalformedForward, 1);
    }
}

#[test]
fn valid_forwards_are_accepted() {
    let plan = "\
### Password store

`dsn:login/fr-001#1`

Needs: impl, test

`[req:login/fr-001#1 --> dsn:login/fr-001#1]`

[ req:login/fr-001#1-->dsn:login/fr-001#1 ]
";
    let report = lint_files(&[(SPEC, VALID), ("specs/001-login/plan.md", plan)]);
    assert_eq!(rules(&report), []);
}

// [test:core/fr-009#1]
#[test]
fn sample_ids_in_fences_and_comments() {
    for (open, close) in [("```markdown", "```"), ("<!--", "-->")] {
        let text = format!("{open}\n`req:login/fr-001#1`\n{close}\n");
        assert_silent_skip(&text, 1, Rule::SampleId, 2);
    }
}

#[test]
fn sample_ids_in_hidden_tool_directories() {
    for path in [
        ".specify/templates/spec-template.md",
        ".claude/skills/specknit-specify/SKILL.md",
    ] {
        let report = lint_files(&[(path, VALID)]);
        assert_eq!(rules(&report), [(Rule::SampleId, Some(3))], "{path}");
        for group in ["<group>", "[GROUP]"] {
            let placeholder = VALID.replace("req:login", &format!("req:{group}"));
            assert_eq!(rules(&lint_files(&[(path, &placeholder)])), [], "{path}");
        }
    }
}

// [test:core/fr-010#1]
#[test]
fn an_id_from_another_feature() {
    let report = lint_files(&[("specs/002-logout/spec.md", VALID)]);
    assert_eq!(rules(&report), [(Rule::WrongGroup, Some(3))]);
}

// [test:core/fr-011#1]
#[test]
fn features_with_the_same_group() {
    let report = lint_files(&[(SPEC, VALID), ("specs/002-login/plan.md", "# Plan\n")]);
    assert_eq!(rules(&report), [(Rule::GroupCollision, None)]);
    assert_eq!(report.findings[0].file, "specs/002-login");
    assert!(report.findings[0].message.contains("specs/001-login"));
}

#[test]
fn a_feature_directory_without_a_group() {
    let report = lint_files(&[("specs/001-вход/plan.md", "# Plan\n")]);
    assert_eq!(rules(&report), [(Rule::InvalidGroup, None)]);
}

#[test]
fn references_are_not_definitions() {
    let text = format!(
        "{VALID}\nCovers:\n- `feat:auth#1`\n\nRelated:\n\n- `req:login/fr-001#1`\n- `impl:login/fr-001#1`\n"
    );
    assert_eq!(rules(&lint_files(&[(SPEC, &text)])), []);
}

#[test]
fn ignored_files_are_not_linted() {
    let broken = VALID.replace("login/", "001-login/");
    let report = lint_files(&[(".gitignore", "drafts/\n"), ("drafts/a.md", &broken)]);
    assert_eq!(rules(&report), []);
}

#[test]
fn windows_line_endings() {
    let report = lint_files(&[(SPEC, &VALID.replace('\n', "\r\n"))]);
    assert_eq!(rules(&report), []);
    let indented = VALID.replace("Needs", "  Needs").replace('\n', "\r\n");
    let report = lint_files(&[(SPEC, &indented)]);
    assert_eq!(rules(&report), [(Rule::MalformedKeyword, Some(7))]);
}

#[test]
fn the_json_report_is_stable() {
    let report = lint_files(&[(SPEC, "- **FR-001**: Sign in.\n")]);
    let mut json = serde_json::to_value(&report).unwrap();
    let message = json["findings"][0]["message"].take();
    assert!(message.as_str().unwrap().contains("req:<group>/fr-001#1"));
    let expected = serde_json::json!({
        "ok": false,
        "findings": [{
            "rule": "missing-id",
            "severity": "error",
            "file": SPEC,
            "line": 1,
            "message": null,
        }],
    });
    assert_eq!(json, expected);
}

#[test]
fn the_command_prints_findings_and_sets_the_exit_code() {
    let dir = tempfile::tempdir().unwrap();
    let output = common::specknit(dir.path(), &["lint"]);
    assert_eq!(
        (common::code(&output), common::stdout(&output).trim()),
        (0, "ok")
    );

    std::fs::create_dir_all(dir.path().join("specs/001-login")).unwrap();
    std::fs::write(dir.path().join(SPEC), "- **FR-001**: Sign in.\n").unwrap();
    let output = common::specknit(dir.path(), &["lint"]);
    assert_eq!(common::code(&output), 1);
    let text = common::stdout(&output);
    assert!(
        text.starts_with("specs/001-login/spec.md:1: error: "),
        "{text}"
    );
    assert!(
        text.ends_with("[missing-id]\nnot ok: 1 error(s), 0 warning(s)\n"),
        "{text}"
    );

    let output = common::specknit(dir.path(), &["lint", "--json"]);
    assert_eq!(common::code(&output), 1);
    let json: serde_json::Value = serde_json::from_str(&common::stdout(&output)).unwrap();
    assert_eq!(json["findings"][0]["rule"], "missing-id");
}
