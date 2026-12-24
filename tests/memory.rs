//! The technology stack, the decision records, and where they show up.

mod common;

use std::thread;

use common::example::{commit, edit, git};
use common::{Sandbox, field, items, tag};
use serde_json::{Value, json};

const STACK: &str = ".specify/memory/stack.md";
const PARSER: &str = ".specify/memory/adr/0001-parser.md";
const LOGS: &str = ".specify/memory/adr/0002-logs.md";
const NEXT: &str = ".specify/memory/adr/0003-other-parser.md";
const SPEC: &str = "specs/001-reader/spec.md";
const PLAN: &str = "specs/001-reader/plan.md";

/// A record. The fields follow the status.
fn record(number: u32, title: &str, status: &str, rest: &str) -> String {
    format!("# ADR-{number:04} — {title}\n\n**Status** {status}\n\n{rest}\n")
}

/// Two requirements, a decision about the first one and one about neither.
fn project() -> Sandbox {
    let project = Sandbox::initialized();
    let requirement = |number: u32| {
        format!(
            "#### FR-00{number}: Rule {number}\n\n`req:reader/fr-00{number}#1`\n\n\
             It MUST work.\n\nNeeds: impl, test\n\n"
        )
    };
    project.write(
        SPEC,
        format!("# Reader\n\n{}{}", requirement(1), requirement(2)),
    );
    project.write(PLAN, "# Plan\n");
    project.write("src/parse/mod.rs", tag("impl:reader/fr-001#1"));
    project.write("src/other.rs", tag("impl:reader/fr-002#1"));
    let tests = ["test:reader/fr-001#1", "test:reader/fr-002#1"].map(tag);
    project.write("tests/reader.rs", tests.concat());
    project.write(
        "Cargo.toml",
        "[package]\ndescription = \"a pest reader\"\nrust-version = \"1.100\"\n\n[dependencies]\npest = \"2\"\nlog = \"0.4\"\n",
    );
    project.write(
        STACK,
        "# Stack\n\n## Platform\n\n| Area | Technology | Evidence | Decision |\n|---|---|---|---|\n\
         | Language | Rust | [`rust-version`](../../Cargo.toml) | - |\n\n\
         ## Libraries\n\n| Area | Technology | Evidence | Decision |\n|---|---|---|---|\n\
         | Parsing | **pest** | [`pest`](../../Cargo.toml), [use](../../src/parse) | [ADR-0001](adr/0001-parser.md) |\n\
         | Logs | log | [`log`](../../Cargo.toml) | [ADR-0002](adr/0002-logs.md) |\n",
    );
    let reasons = "## Context\n\nIt is about `req:reader/fr-001`, and rests on the \
                   [language](../stack.md#platform).\n\n## Alternatives\n\nThe compiler was too old for nom.\n";
    project.write(PARSER, record(1, "Parse with pest", "Accepted", reasons));
    project.write(
        LOGS,
        record(2, "Log with log", "Accepted", "## Context\n\nLogs.\n"),
    );
    project
}

/// The project with a proposal to replace the first decision.
fn with_proposal() -> Sandbox {
    let project = project();
    let fields =
        "**Supersedes** [ADR-0001](0001-parser.md)\n\n## Context\n\nThe compiler is new.\n";
    project.write(NEXT, record(3, "Parse with nom", "Proposed", fields));
    project
}

fn accept(project: &Sandbox) {
    edit(project, NEXT, "Proposed", "Accepted");
    let successor = "Superseded\n\n**Superseded by** [ADR-0003](0003-other-parser.md)";
    edit(project, PARSER, "Accepted", successor);
}

#[track_caller]
fn json(project: &Sandbox, args: &[&str]) -> Value {
    project
        .run(&[args, &["--json"]].concat())
        .assert_code(0)
        .json()
}

#[track_caller]
fn brief(project: &Sandbox, requirement: &str) -> Value {
    json(
        project,
        &["context", "--brief", "--requirement", requirement],
    )
}

/// Rule, file and line of each finding.
#[track_caller]
fn findings(project: &Sandbox) -> Vec<(String, String, u64)> {
    let report = project.run(&["lint", "--json"]).json();
    let findings = report["findings"].as_array().unwrap().iter();
    let text = |value: &Value| value.as_str().unwrap().to_string();
    findings
        .map(|f| {
            (
                text(&f["rule"]),
                text(&f["file"]),
                f["line"].as_u64().unwrap(),
            )
        })
        .collect()
}

#[track_caller]
fn assert_findings(project: &Sandbox, expected: &[(&str, &str, u64)]) {
    let found = findings(project);
    let found: Vec<_> = found
        .iter()
        .map(|(rule, file, line)| (rule.as_str(), file.as_str(), *line))
        .collect();
    assert_eq!(found, expected, "{}", project.run(&["lint"]));
}

// [test:project-memory/fr-001#1]
#[test]
fn both_documents_are_optional_and_never_replaced() {
    let project = Sandbox::initialized();
    for name in ["stack", "adr"] {
        let path = format!(".specify/templates/{name}-template.md");
        assert!(project.path().join(path).is_file(), "{name}");
    }
    let memory = project.path().join(".specify/memory");
    let files = || std::fs::read_dir(&memory).unwrap().count();
    assert_eq!(files(), 1, "only the constitution");
    project.run(&["lint"]).assert_code(0);
    project.run(&["check"]).assert_code(0);
    assert_eq!(json(&project, &["adr", "list"])["total"], 0);
    project.run(&["feature", "new", "Login"]).assert_code(0);
    let context = json(&project, &["context"]);
    assert_eq!(
        (&context["stack"], &context["decisions"]),
        (&json!([]), &json!([]))
    );
    let text = project.run(&["context"]);
    assert!(!text.stdout().contains("Decisions"), "{text}");
    assert_eq!(files(), 1);

    project.write(STACK, "mine\r\n");
    project.write(PARSER, "mine, too");
    project
        .run(&["init", "--force", "--claude-md"])
        .assert_code(0);
    project.run(&["stack", "setup"]).assert_code(0);
    project.run(&["adr", "new", "Parser"]).assert_code(0);
    assert_eq!(project.read(STACK), "mine\r\n");
    assert_eq!(project.read(PARSER), "mine, too");
}

// [test:project-memory/fr-002#1]
#[test]
fn the_stack_is_created_once() {
    let project = Sandbox::initialized();
    let missing = project.run(&["stack"]);
    assert!(
        missing
            .assert_code(2)
            .stderr()
            .contains("specknit stack setup")
    );
    assert_eq!(json(&project, &["stack", "setup"])["created"], true);
    assert_eq!(json(&project, &["stack"])["unfinished"], true);
    project.run(&["lint"]).assert_code(0);
    let text = project.read(STACK) + "\nMy note.\n";
    project.write(STACK, &text);
    for _ in 0..2 {
        assert_eq!(json(&project, &["stack", "setup"])["created"], false);
        assert_eq!(project.read(STACK), text);
    }
    assert_eq!(items(project.path()), Vec::<String>::new());
}

// [test:project-memory/fr-003#1]
#[test]
fn an_entry_shows_the_current_line_of_its_evidence() {
    let project = project();
    let report = json(&project, &["stack"]);
    let entries = report["entries"].as_array().unwrap();
    assert_eq!(
        field(&report["entries"], "area"),
        ["Language", "Parsing", "Logs"]
    );
    assert_eq!(entries[1]["technology"], "pest");
    assert_eq!(entries[1]["section"], "Libraries");
    assert_eq!(entries[1]["decisions"], json!([PARSER]));
    // and not the description, which has the word as well
    let evidence = &entries[1]["evidence"];
    assert_eq!(
        (&evidence[0]["line"], &evidence[0]["text"]),
        (&json!(6), &json!("pest = \"2\""))
    );
    assert_eq!(evidence[1], json!({"target": "src/parse"}));

    edit(&project, "Cargo.toml", "1.100", "1.101");
    let text = project.run_in("src", &["stack"]);
    let line = "Cargo.toml:3  rust-version = \"1.101\"";
    assert!(text.assert_code(0).stdout().contains(line), "{text}");

    project.write(STACK, "| Area | Technology |\n|---|---|\n");
    let broken = project.run(&["stack"]);
    assert!(
        broken.assert_code(2).stderr().contains("column evidence"),
        "{broken}"
    );
}

#[test]
fn files_outside_of_the_repository_are_not_shown() {
    let outer = Sandbox::new();
    outer.write("secret.txt", "token = 1\n");
    outer.run(&["init", "inner"]).assert_code(0);
    let row = "| A | B | [`token`](../../../secret.txt) | - |";
    let table = format!("| Area | Technology | Evidence | Decision |\n|---|---|---|---|\n{row}\n");
    outer.write("inner/.specify/memory/stack.md", table);
    let result = outer.run_in("inner", &["stack", "--json"]);
    assert!(
        !result.assert_code(0).stdout().contains("token = 1"),
        "{result}"
    );
}

// [test:project-memory/fr-004#1]
#[test]
fn records_that_are_created_together_get_their_own_numbers() {
    let project = Sandbox::initialized();
    let title = "Use `x` & \"y\"";
    let first = json(&project, &["adr", "new", title]);
    assert_eq!(first["file"], ".specify/memory/adr/0001-use-x-y.md");
    let text = project.read(".specify/memory/adr/0001-use-x-y.md");
    assert!(text.starts_with(&format!("# ADR-0001 — {title}\n\n**Status** Proposed\n")));
    assert!(!text.contains("[DATE]"));

    thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                project
                    .run(&["adr", "new", "Same", "title"])
                    .assert_code(0)
                    .code()
            });
        }
    });
    let all = json(&project, &["adr", "list", "--status", "proposed"]);
    let ids: Vec<String> = (1..=9).map(|n| format!("ADR-{n:04}")).collect();
    assert_eq!(field(&all["decisions"], "id"), ids);

    // a gap is not filled, because the number may have been used before
    std::fs::remove_file(
        project
            .path()
            .join(".specify/memory/adr/0004-same-title.md"),
    )
    .unwrap();
    assert_eq!(
        json(&project, &["adr", "new", "登录"])["file"],
        ".specify/memory/adr/0010-decision.md"
    );
    project.run(&["adr", "new", " "]).assert_code(2);
    project.run(&["lint"]).assert_code(0);
}

// [test:project-memory/fr-005#1]
#[test]
fn a_list_names_the_successor_and_what_it_cannot_read() {
    let project = with_proposal();
    accept(&project);
    let all = json(&project, &["adr", "list"]);
    assert_eq!(
        field(&all["decisions"], "status"),
        ["superseded", "accepted", "accepted"]
    );
    assert_eq!(all["decisions"][0]["current"], "ADR-0003");
    let accepted = json(&project, &["adr", "list", "--status", "accepted"]);
    assert_eq!(
        field(&accepted["decisions"], "id"),
        ["ADR-0002", "ADR-0003"]
    );

    edit(&project, LOGS, "Accepted", "Agreed");
    let accepted = project.run(&["adr", "list", "--status", "accepted"]);
    let text = accepted.assert_code(0).stdout();
    assert!(
        text.contains(&format!("⚠ {LOGS} has no known status")),
        "{text}"
    );
    project
        .run(&["adr", "list", "--status", "agreed"])
        .assert_code(2);
}

// [test:project-memory/fr-006#1]
#[test]
fn a_record_is_shown_with_what_became_of_it() {
    let project = with_proposal();
    let shown = json(&project, &["adr", "show", "0001"]);
    assert_eq!(shown["proposals"], json!(["ADR-0003"]));
    assert_eq!(shown["current"], Value::Null);
    assert_eq!(shown["requirements"], json!(["req:reader/fr-001"]));
    assert_eq!(shown["text"], project.read(PARSER));

    accept(&project);
    let shown = project.run(&["adr", "show", "ADR-1"]);
    let text = shown.assert_code(0).stdout();
    assert!(text.contains("The current decision is ADR-0003"), "{text}");
    assert!(text.contains("The compiler was too old for nom."), "{text}");

    // nobody has accepted these, whatever the old record says
    for status in ["Proposed", "Rejected"] {
        edit(&project, NEXT, "Accepted", status);
        assert_eq!(
            json(&project, &["adr", "show", "1"])["current"],
            Value::Null
        );
        let brief = brief(&project, "reader/fr-001");
        assert_eq!(field(&brief["decisions"], "id"), ["ADR-0001"]);
        edit(&project, NEXT, status, "Accepted");
    }

    project.run(&["adr", "show", "9"]).assert_code(2);
    project.write(
        ".specify/memory/adr/0002-twice.md",
        "# Twice\n\n**Status** Accepted\n",
    );
    let twice = project.run(&["adr", "show", "2"]);
    assert!(
        twice.assert_code(2).stderr().contains("0002-twice.md"),
        "{twice}"
    );
}

// [test:project-memory/fr-007#1]
mod broken_records {
    use super::*;

    #[test]
    fn sound_ones_and_a_proposal_are_clean() {
        let project = with_proposal();
        assert_findings(&project, &[]);
        accept(&project);
        assert_findings(&project, &[]);
        project.write(".specify/memory/adr/README.md", "All decisions.\n");
        assert_findings(&project, &[]);
    }

    #[test]
    fn numbers_and_status() {
        let project = project();
        let copy = ".specify/memory/adr/0002-parser.md";
        project.write(copy, record(4, "Again", "Maybe", ""));
        project.write(".specify/memory/adr/idea.md", "# Idea\n");
        assert_findings(
            &project,
            &[
                ("decision-number", copy, 1),
                ("decision-number", copy, 1),
                ("decision-status", copy, 3),
                ("decision-number", ".specify/memory/adr/idea.md", 1),
            ],
        );
        let result = project.run(&["lint"]);
        let text = result.assert_code(1).stdout();
        assert!(
            text.contains(&format!("also the number of {LOGS}")),
            "{text}"
        );
    }

    #[test]
    fn references_that_lead_to_nothing() {
        let project = project();
        edit(&project, STACK, "../../src/parse", "../../src/gone");
        edit(&project, STACK, "[`log`]", "[`tracing`]");
        edit(&project, PARSER, "req:reader/fr-001", "req:reader/fr-009");
        edit(&project, PARSER, "#platform", "#language");
        let link = |target: &str| format!("See [it](../../.specify/memory/{target}).\n");
        // a broken link to anything else is not about the records
        let plan = link("adr/0007-x.md") + &link("adr/0001-parser.md") + "[a](gone.md)\n";
        project.write(PLAN, plan);
        assert_findings(
            &project,
            &[
                ("broken-link", PARSER, 7),
                ("broken-link", PARSER, 7),
                ("broken-link", STACK, 13),
                ("broken-link", STACK, 14),
                ("broken-link", PLAN, 1),
            ],
        );
        project.write(STACK, "# Stack\n\nNothing yet.\n");
        assert!(findings(&project).contains(&("stack-table".into(), STACK.into(), 1)));
    }

    #[test]
    fn replacements_that_one_side_does_not_know() {
        let project = with_proposal();
        edit(&project, NEXT, "Proposed", "Accepted");
        assert_findings(&project, &[("replacement", NEXT, 5)]);

        let project = with_proposal();
        accept(&project);
        edit(&project, NEXT, "Accepted", "Rejected");
        assert_findings(&project, &[("replacement", PARSER, 5)]);
        edit(&project, NEXT, "Rejected", "Accepted");
        edit(
            &project,
            NEXT,
            "**Supersedes** [ADR-0001](0001-parser.md)",
            "**Supersedes** ADR-0001",
        );
        assert_findings(
            &project,
            &[("replacement", PARSER, 5), ("replacement", NEXT, 5)],
        );
    }

    #[test]
    fn a_circle_is_found_once_and_has_no_current_decision() {
        let project = with_proposal();
        accept(&project);
        let back = "Superseded\n\n**Superseded by** [ADR-0001](0001-parser.md)";
        edit(&project, NEXT, "Accepted", back);
        edit(
            &project,
            PARSER,
            "## Context",
            "**Supersedes** [ADR-0003](0003-other-parser.md)\n\n## Context",
        );
        assert_findings(&project, &[("replacement", PARSER, 5)]);
        let shown = json(&project, &["adr", "show", "1"]);
        assert_eq!(shown["current"], Value::Null);
        assert_eq!(
            brief(&project, "reader/fr-001")["decisions"][0]["id"],
            "ADR-0001"
        );
    }
}

// [test:project-memory/fr-008#1]
#[test]
fn a_record_that_would_change_the_trace_is_reported() {
    let project = with_proposal();
    let trace = || project.run(&["trace", "--json"]).stdout().to_string();
    let before = trace();
    std::fs::remove_dir_all(project.path().join(".specify/memory")).unwrap();
    assert_eq!(trace(), before, "the records are not part of it");

    let id = "`dsn:reader/fr-001#1`";
    let forward = "[req:reader/fr-001#1 --> dsn:reader/fr-001#1]";
    let text = format!("## Related\n\n{id}\n\n{forward}\n");
    project.write(PARSER, record(1, "Parse", "Accepted", &text));
    assert_findings(
        &project,
        &[("sample-id", PARSER, 7), ("sample-id", PARSER, 9)],
    );
    let result = project.run(&["lint"]);
    assert!(
        result.stdout().contains("mention it inside a sentence"),
        "{result}"
    );
}

// [test:project-memory/fr-009#1]
mod selection {
    use super::*;

    /// IDs of the decisions and areas of the entries.
    #[track_caller]
    fn selected(project: &Sandbox, requirement: &str) -> (Vec<String>, Vec<String>) {
        let brief = brief(project, requirement);
        let texts = |list: &str, name: &str| {
            let texts = field(&brief[list], name).into_iter();
            texts.map(str::to_string).collect()
        };
        (texts("decisions", "id"), texts("stack", "area"))
    }

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn ids_evidence_and_links_between_the_records() {
        let project = project();
        let expected = (names(&["ADR-0001"]), names(&["Language", "Parsing"]));
        assert_eq!(selected(&project, "reader/fr-001"), expected);
        let brief = brief(&project, "reader/fr-001");
        assert_eq!(
            brief["decisions"][0]["reasons"],
            json!([
                "names req:reader/fr-001",
                format!("reason for pest in {STACK}:13")
            ])
        );
        assert_eq!(
            brief["stack"][1]["reasons"],
            json!(["its evidence has src/parse/mod.rs", "decided in ADR-0001"])
        );
        assert_eq!(brief["memory"]["unrelated_decisions"], 1);
        assert_eq!(brief["memory"]["unrelated_stack_entries"], 1);
        // nothing is written about the other requirement
        assert_eq!(selected(&project, "reader/fr-002"), (vec![], vec![]));
    }

    #[test]
    fn links_in_the_plan() {
        let project = project();
        let link = |target: &str| format!("See [it](../../.specify/memory/{target}).\n");
        project.write(PLAN, link("adr/0002-logs.md"));
        let expected = (names(&["ADR-0002"]), names(&["Logs"]));
        assert_eq!(selected(&project, "reader/fr-002"), expected);
        project.write(PLAN, link("stack.md#platform"));
        assert_eq!(
            selected(&project, "reader/fr-002"),
            (vec![], names(&["Language"]))
        );
        // too vague, or no link
        project.write(
            PLAN,
            link("stack.md") + "ADR-0002\n<!-- [x](../../.specify/memory/adr/0002-logs.md) -->\n",
        );
        assert_eq!(selected(&project, "reader/fr-002"), (vec![], vec![]));
    }

    #[test]
    fn a_superseded_decision_leads_to_the_current_one() {
        let project = with_proposal();
        accept(&project);
        let brief = brief(&project, "reader/fr-001");
        assert_eq!(field(&brief["decisions"], "id"), ["ADR-0003", "ADR-0001"]);
        assert_eq!(
            brief["decisions"][0]["reasons"],
            json!(["replaced ADR-0001"])
        );
        assert_eq!(brief["decisions"][1]["current"], "ADR-0003");
        assert!(brief["decisions"][1].get("text").is_none());
    }

    #[test]
    fn a_changed_manifest_selects_its_entries() {
        let project = project();
        git(&project, &["init", "--quiet", "--initial-branch=main"]);
        commit(&project);
        edit(&project, "Cargo.toml", "log = \"0.4\"", "log = \"0.5\"");
        let brief = json(&project, &["context", "--brief", "--base", "main"]);
        assert_eq!(
            field(&brief["stack"], "area"),
            ["Language", "Parsing", "Logs"]
        );
    }
}

// [test:project-memory/fr-010#1]
#[test]
fn tasks_come_with_places_and_no_text() {
    let project = project();
    project.write(
        "specs/001-reader/tasks.md",
        "- [ ] T001 Read in src/new.rs (`req:reader/fr-001#1`)\n",
    );
    let args = ["context", "--feature", "reader"];
    let context = json(&project, &args);
    let decision = &context["decisions"][0];
    assert_eq!(
        (&decision["file"], &decision["status"]),
        (&json!(PARSER), &json!("accepted"))
    );
    assert!(decision.get("text").is_none());
    assert_eq!(field(&context["stack"], "area"), ["Language", "Parsing"]);
    let text = project.run(&args);
    for part in [
        "Parsing: pest",
        "Cargo.toml:6  pest = \"2\"",
        "ADR-0001 \"Parse with pest\"  accepted",
        "1 of 3 entries of the stack and 1 of 2 decisions",
    ] {
        assert!(text.stdout().contains(part), "{part}: {text}");
    }
    assert!(!text.stdout().contains("too old"), "{text}");
}

// [test:project-memory/fr-011#1]
#[test]
fn the_brief_quotes_decisions_within_its_limit() {
    let project = project();
    let args = ["context", "--brief", "--requirement", "reader/fr-001"];
    let text = project.run(&args).assert_code(0).stdout().to_string();
    for part in [
        "- Decision `ADR-0001` Parse with pest, **accepted**",
        "\n> The compiler was too old for nom.",
        "`Cargo.toml:3`: `rust-version = \"1.100\"`",
        "See `specknit stack` and `specknit adr list`",
    ] {
        assert!(text.contains(part), "{part}\n{text}");
    }
    // as a file of the project, it adds nothing to the trace
    let before = items(project.path());
    project.write("brief.md", &text);
    assert_eq!(items(project.path()), before);

    edit(
        &project,
        PARSER,
        "## Alternatives",
        &format!("{}\n## Alternatives", "a long reason\n".repeat(900)),
    );
    let limited = [&args[..], &["--json", "--max-bytes", "9000"]].concat();
    let result = project.run(&limited);
    assert!(result.assert_code(0).stdout().len() <= 9000);
    let omitted = &result.json()["omitted"];
    assert!(field(omitted, "list").contains(&"decisions"), "{omitted}");
}

// [test:project-memory/fr-012#1]
#[test]
fn a_query_goes_from_a_requirement_to_its_decision_and_back() {
    let project = project();
    let report = json(&project, &["query", "reader/fr-001"]);
    assert_eq!(field(&report["decisions"], "id"), ["ADR-0001"]);
    assert_eq!(
        json(&project, &["query", "reader/fr-002"])["decisions"],
        json!([])
    );

    let by_number = json(&project, &["query", "ADR-0001"]);
    assert_eq!(
        by_number["subject"],
        json!({"kind": "decision", "name": "ADR-0001"})
    );
    assert_eq!(
        field(&by_number["requirements"], "id"),
        ["req:reader/fr-001#1"]
    );
    assert_eq!(field(&by_number["decisions"], "id"), ["ADR-0001"]);
    assert_eq!(json(&project, &["query", "--file", PARSER]), by_number);

    let alone = project.run(&["query", "adr-2"]);
    assert!(
        alone
            .assert_code(0)
            .stdout()
            .contains("names no requirement"),
        "{alone}"
    );
    project.run(&["query", "ADR-0009"]).assert_code(2);
}

// [test:project-memory/sc-001#1]
#[test]
fn a_decision_goes_from_its_proposal_to_its_successor() {
    let project = project();
    // the output of `trace --json` is the one of flashtrace
    let state = || {
        let trace = project.run(&["trace", "--json"]);
        (
            items(project.path()),
            trace.code(),
            trace.stdout().to_string(),
        )
    };
    let before = state();
    let plan = project.read(PLAN);

    let brief_now = brief(&project, "reader/fr-001");
    assert_eq!(
        brief_now["stack"][0]["evidence"][0]["text"],
        "rust-version = \"1.100\""
    );
    let text = brief_now["decisions"][0]["text"].as_str().unwrap();
    assert!(text.contains("The compiler was too old for nom."));

    let new = json(&project, &["adr", "new", "Other parser"]);
    assert_eq!(new["file"], NEXT);
    edit(
        &project,
        NEXT,
        "**Supersedes** None",
        "**Supersedes** [ADR-0001](0001-parser.md)",
    );
    let proposed = &brief(&project, "reader/fr-001")["decisions"];
    assert_eq!(field(proposed, "id"), ["ADR-0001"]);
    assert_eq!(proposed[0]["status"], "accepted");
    assert_eq!(proposed[0]["proposals"], json!(["ADR-0003"]));

    accept(&project);
    project.run(&["lint"]).assert_code(0);
    let accepted = &brief(&project, "reader/fr-001")["decisions"];
    assert_eq!(field(accepted, "id"), ["ADR-0003", "ADR-0001"]);
    assert!(
        project
            .read(PARSER)
            .contains("The compiler was too old for nom.")
    );

    assert_eq!(state(), before);
    assert_eq!(project.read(PLAN), plan);
}
