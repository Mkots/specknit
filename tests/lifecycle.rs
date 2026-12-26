//! `changes.toml`: what became of requirements.

mod common;

use common::example::{commit, edit, git, repository};
use common::rewrite::{decide, remove, target};
use common::{CliResult, Sandbox, field, tag};
use serde_json::{Value, json};

const SPEC: &str = "specs/001-greeting/spec.md";
const ESCAPING: &str = "specs/002-escaping/spec.md";
const CHANGES: &str = "specs/001-greeting/changes.toml";
const SPLIT: &str = r#"[[changes]]
type = "split"
from = ["req:greeting/fr-002#1"]
to = ["req:greeting/fr-003#1", "req:greeting/fr-004#1"]
reason = "The page and the title fail apart"
decided_by = "Ada"
"#;

fn requirement(id: &str, text: &str) -> String {
    let title = id.rsplit(['/', '#']).nth(1).unwrap().to_uppercase();
    format!("\n### {title}: {text}\n\n`{id}`\n\nIt MUST {text}.\n\nNeeds: impl, test\n")
}

/// Take a requirement of the example out of its document.
#[track_caller]
fn without(project: &Sandbox, file: &str, id: &str) {
    let text = project.read(file);
    let at = text.find(&format!("`{id}`")).expect("it is there");
    let start = text[..at].rfind("### ").unwrap();
    let end = text[at..].find("### ").map_or(text.len(), |end| at + end);
    project.write(file, text[..start].to_string() + &text[end..]);
}

fn add(project: &Sandbox, file: &str, id: &str, text: &str) {
    let spec = project.read(file) + &requirement(id, text);
    project.write(file, spec);
}

/// `FR-002` of the example is split, with a record.
fn split() -> Sandbox {
    let project = repository();
    without(&project, SPEC, "req:greeting/fr-002#1");
    add(&project, SPEC, "req:greeting/fr-003#1", "greet the world");
    add(&project, SPEC, "req:greeting/fr-004#1", "have a title");
    project.write(CHANGES, SPLIT);
    project
}

fn record(kind: &str, from: &[&str], to: &[&str]) -> String {
    let why = "reason = \"Nobody needs it\"\ndecided_by = \"Ada\"";
    format!("[[changes]]\ntype = \"{kind}\"\nfrom = {from:?}\nto = {to:?}\n{why}\n")
}

#[track_caller]
fn json_of(project: &Sandbox, args: &[&str]) -> Value {
    project.run(&[args, &["--json"]].concat()).json()
}

fn review(project: &Sandbox) -> CliResult {
    let result = project.run(&["review", "--base", "main"]);
    result.assert_code(0);
    result
}

/// The recorded changes of the review.
fn records(project: &Sandbox) -> Value {
    json_of(project, &["review", "--base", "main"])["records"].clone()
}

/// Rule, severity, line and message of the findings.
fn findings(project: &Sandbox) -> Vec<(String, String, u64, String)> {
    let report = json_of(project, &["lint"]);
    let findings = report["findings"].as_array().unwrap().iter();
    let findings = findings.map(|finding| {
        let text = |name: &str| finding[name].as_str().unwrap().to_string();
        assert_eq!(text("file"), CHANGES, "{finding:#}");
        let line = finding["line"].as_u64().unwrap();
        (text("rule"), text("severity"), line, text("message"))
    });
    findings.collect()
}

#[track_caller]
fn assert_finding(project: &Sandbox, rule: &str, line: u64, message: &str) {
    let found = findings(project);
    let [(is, severity, at, text)] = &found[..] else {
        panic!("not one finding: {found:#?}");
    };
    assert_eq!((is.as_str(), *at), (rule, line), "{text}");
    assert_eq!(severity, "error");
    assert!(text.contains(message), "{text}");
}

// [test:lifecycle/fr-001#1]
#[test]
fn a_feature_says_what_became_of_requirements() {
    let project = split();
    let shown = records(&project);
    assert_eq!(shown[0]["type"], "split");
    assert_eq!(shown[0]["from"], json!(["req:greeting/fr-002#1"]));
    assert_eq!(shown[0]["reason"], "The page and the title fail apart");
    assert_eq!(shown[0]["decided_by"], "Ada");
    assert_eq!(
        (&shown[0]["file"], &shown[0]["line"]),
        (&json!(CHANGES), &json!(2))
    );
    project.run(&["lint"]).assert_code(0);

    // about a requirement of another feature
    let elsewhere = "specs/002-escaping/changes.toml";
    std::fs::rename(project.path().join(CHANGES), project.path().join(elsewhere)).unwrap();
    assert_eq!(records(&project)[0]["file"], elsewhere);
    project.run(&["lint"]).assert_code(0);
    std::fs::remove_file(project.path().join(elsewhere)).unwrap();

    let old = "req:greeting/fr-002#1";
    let one = ["req:greeting/fr-003#1"];
    for (text, line, message) in [
        (
            "[[changes]]\nkind = \"split\"\n".to_string(),
            2,
            "unknown field `kind`",
        ),
        (
            record("renamed", &[old], &one),
            2,
            "unknown variant `renamed`",
        ),
        (
            record("split", &["FR-002#1"], &one),
            3,
            "`FR-002#1` is no ID",
        ),
        (
            record("split", &["req:greeting/fr-002"], &one),
            3,
            "the revision is missing",
        ),
        (
            record("moved", &["test:greeting/fr-002#1"], &one),
            3,
            "is no requirement",
        ),
        (
            record("split", &[old], &one),
            2,
            "a split makes several requirements of one",
        ),
        (
            record("merged", &[old], &one),
            2,
            "a merge makes one requirement of several",
        ),
        (record("moved", &[old], &[old]), 2, "one other ID"),
        (record("replaced", &[old], &[]), 2, "a replacement has"),
        (record("withdrawn", &[old], &one), 2, "no new ones"),
        (
            record("deprecated", &[], &[]),
            2,
            "which requirement is deprecated",
        ),
        (
            record("replaced", &[old, old], &one),
            2,
            "names req:greeting/fr-002 twice",
        ),
        (
            record("withdrawn", &[old], &[]).replace("\"Ada\"", "\" \""),
            2,
            "a withdrawal needs a reason and the name",
        ),
    ] {
        project.write(CHANGES, text);
        for args in [&["review", "--base", "main"][..], &["query", "greeting"]] {
            let result = project.run(args);
            result.assert_code(2);
            let place = format!("{CHANGES}:{line}: ");
            assert!(result.stderr().contains(&place), "{result}");
            assert!(result.stderr().contains(message), "{result}");
        }
        assert_finding(&project, "broken-change", line, message);
    }
}

// [test:lifecycle/fr-002#1]
#[test]
fn a_decision_about_a_baseline_follows_the_same_rules() {
    for (line, message) in [
        (
            "| registration/fr-004 | | split | registration/fr-008 | | | |",
            "a split makes several requirements of one",
        ),
        (
            "| registration/fr-004 | | renamed | registration/fr-008, registration/fr-009 | | | |",
            "a move gives one requirement one other ID",
        ),
        (
            "| registration/fr-004 | | removed | | Nobody needs it | | |",
            "a withdrawal needs a reason and the name",
        ),
    ] {
        let project = target();
        remove(&project, 4);
        decide(&project, line);
        let result = project.run(&["baseline", "diff", "original"]);
        result.assert_code(1);
        assert!(result.stdout().contains(message), "{result}");
    }
    // They are private, and no history of the project.
    let project = target();
    let query = json_of(&project, &["query", "registration"]);
    assert_eq!(query["history"], Value::Null);
}

// [test:lifecycle/fr-003#1]
mod the_review {
    use super::*;

    #[test]
    fn shows_a_split_as_one_change() {
        let project = split();
        let report = json_of(&project, &["review", "--base", "main"]);
        let new = ["req:greeting/fr-003#1", "req:greeting/fr-004#1"];
        let all = json!(["req:greeting/fr-002#1", new[0], new[1]]);
        assert_eq!(report["records"][0]["changes"], all);
        assert_eq!(report["records"].as_array().unwrap().len(), 1);
        // for programs that know no records
        assert_eq!(report["changes"].as_array().unwrap().len(), 3);

        let text = review(&project);
        let start = format!(
            "req:greeting/fr-002#1 was split into {}\n    recorded in {CHANGES}:2\n    \
             because: The page and the title fail apart (Ada)\n",
            new.join(", ")
        );
        for part in [
            &start,
            "        text: Without a name, the page MUST greet the world.\n",
            "        text: It MUST have a title.\n",
            "impl:greeting/fr-002#1  packages/greeting/src/index.ts:2  no longer needed",
            "do not count for the new requirements",
            "\n1 recorded change to review.\nNo other requirement changed.\n",
        ] {
            assert!(text.stdout().contains(part), "{part}\n{text}");
        }
        assert_eq!(text.stdout().matches("FR-003: ").count(), 1, "{text}");

        // without the record as before
        std::fs::remove_file(project.path().join(CHANGES)).unwrap();
        let text = review(&project);
        assert!(
            text.stdout().contains("3 requirements to review."),
            "{text}"
        );
        assert_eq!(records(&project), Value::Null);
    }

    #[test]
    fn shows_every_kind_as_one_change() {
        // a merge into a requirement that goes on
        let project = repository();
        without(&project, SPEC, "req:greeting/fr-002#1");
        edit(&project, SPEC, "greeting/fr-001#1", "greeting/fr-001#2");
        let both = ["req:greeting/fr-001#1", "req:greeting/fr-002#1"];
        project.write(CHANGES, record("merged", &both, &["req:greeting/fr-001#2"]));
        let expected = json!(["req:greeting/fr-001#2", "req:greeting/fr-002#1"]);
        assert_eq!(records(&project)[0]["changes"], expected);
        project.run(&["lint"]).assert_code(0);

        // a move to another feature
        let project = repository();
        without(&project, SPEC, "req:greeting/fr-002#1");
        add(
            &project,
            ESCAPING,
            "req:escaping/fr-002#1",
            "greet the world",
        );
        let new = "req:escaping/fr-002#1";
        for kind in ["moved", "replaced"] {
            project.write(CHANGES, record(kind, &both[1..], &[new]));
            assert_eq!(records(&project)[0]["changes"], json!([both[1], new]));
            project.run(&["lint"]).assert_code(0);
        }

        let project = repository();
        without(&project, SPEC, "req:greeting/fr-002#1");
        project.write(CHANGES, record("withdrawn", &both[1..], &[]));
        assert_eq!(records(&project)[0]["changes"], json!([both[1]]));
        let text = review(&project);
        let part = "Check whether its code and tests should go as well.";
        assert!(text.stdout().contains(part), "{text}");
        project.run(&["lint"]).assert_code(0);
    }

    #[test]
    fn leaves_old_records_out() {
        let project = split();
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        edit(&project, SPEC, "have a title", "have a short title");
        assert_eq!(records(&project), Value::Null);
        let text = review(&project);
        assert!(text.stdout().contains("1 requirement to review."), "{text}");

        // the next change of a part is another one
        without(&project, SPEC, "req:greeting/fr-004#1");
        let next = record("withdrawn", &["req:greeting/fr-004#1"], &[]);
        project.write(CHANGES, format!("{SPLIT}\n{next}"));
        let shown = records(&project);
        assert_eq!(field(&shown, "type"), ["withdrawn"]);
        assert_eq!(shown[0]["changes"], json!(["req:greeting/fr-004#1"]));
    }

    #[test]
    fn shows_a_record_that_comes_later() {
        let project = split();
        std::fs::remove_file(project.path().join(CHANGES)).unwrap();
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        project.write(CHANGES, SPLIT);
        let shown = records(&project);
        assert_eq!(
            (&shown[0]["type"], &shown[0]["changes"]),
            (&json!("split"), &json!([]))
        );
    }
}

// [test:lifecycle/fr-004#2]
#[test]
fn a_successor_inherits_no_evidence() {
    let project = repository();
    // the same text with another ID, and the old tags
    let text = project
        .read(SPEC)
        .replace("`req:greeting/fr-002#1`", "`req:greeting/fr-009#1`");
    let text = text.replace("test:greeting/fr-002-page", "test:greeting/fr-009-page");
    project.write(SPEC, text);
    let state = |project: &Sandbox| {
        let mut states = Vec::new();
        for args in [&["trace"][..], &["verify"], &["gate"], &["matrix"]] {
            let result = project.run(&[args, &["--json"]].concat());
            states.push((result.code(), result.stdout().to_string()));
        }
        // an unmodified flashtrace, if CI has one
        if let Ok(flashtrace) = std::env::var("FLASHTRACE_BIN") {
            let result = project.run_program(&flashtrace, &[]);
            states.push((result.code(), result.stdout().to_string()));
        }
        states
    };
    let before = state(&project);
    assert_eq!(before[0].0, 1, "{}", before[0].1);
    let moved = record(
        "moved",
        &["req:greeting/fr-002#1"],
        &["req:greeting/fr-009#1"],
    );
    project.write(CHANGES, moved);
    assert_eq!(state(&project), before);
    let query = json_of(&project, &["query", "greeting/fr-009"]);
    let missing = &query["requirements"][0]["missing"];
    let needs = [
        "impl:greeting/fr-009#1",
        "test:greeting/fr-009#1",
        "test:greeting/fr-009-page#1",
    ];
    assert_eq!(missing, &json!(needs));
}

#[test]
fn a_successor_inherits_no_review() {
    let project = Sandbox::initialized();
    let spec = "specs/001-wallet/spec.md";
    let table = |id: &str| {
        format!(
            "# Scenarios\n\n| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |\n\
             |---|---|---|---|---|---|---|---|\n\
             | Shown | success | yes | {} | contracts/wallet.md | test:wallet/{id} | | no |\n",
            id.to_uppercase()
        )
    };
    let write = |id: &str| {
        let text = requirement(&format!("req:wallet/{id}#1"), "show the balance");
        project.write(spec, format!("# Feature Specification: Wallet\n{text}"));
        project.write("specs/001-wallet/scenarios.md", table(id));
        let test = tag(&format!("test:wallet/{id}#1")) + "test(\"balance\", () => {});\n";
        let import = "import { test } from \"vitest\";\n".to_string();
        project.write("web/wallet.test.ts", import + &test);
        project.write("web/wallet.ts", tag(&format!("impl:wallet/{id}#1")));
        common::report::Report::new("vitest", "web", "web")
            .test(&project, "wallet.test.ts", "balance", "passed")
            .write(&project);
    };
    let state = || {
        let report = json_of(&project, &["scenarios", "--feature", "wallet"]);
        report["scenarios"][0]["review"]["state"].clone()
    };
    project.write("specs/001-wallet/contracts/wallet.md", "# Wallet\n");
    write("fr-001");
    common::review::approve(&project, "wallet", "Shown");
    assert_eq!(state(), "current");
    // even if the code and the test follow
    write("fr-002");
    let moved = record("moved", &["req:wallet/fr-001#1"], &["req:wallet/fr-002#1"]);
    project.write("specs/001-wallet/changes.toml", moved);
    assert_ne!(state(), "current");
}

// [test:lifecycle/fr-005#1]
#[test]
fn a_query_shows_where_a_requirement_came_from_and_went() {
    let project = split();
    commit(&project);
    without(&project, SPEC, "req:greeting/fr-004#1");
    add(&project, ESCAPING, "req:escaping/fr-002#1", "have a title");
    let moved = record(
        "moved",
        &["req:greeting/fr-004#1"],
        &["req:escaping/fr-002#1"],
    );
    project.write("specs/002-escaping/changes.toml", moved);
    project.run(&["lint"]).assert_code(0);
    let kinds = |name: &str| {
        let report = json_of(&project, &["query", name]);
        let history = report["history"].clone();
        match history {
            Value::Null => Vec::new(),
            history => field(&history, "type")
                .into_iter()
                .map(str::to_string)
                .collect(),
        }
    };
    // all steps, the earliest first
    assert_eq!(kinds("escaping/fr-002"), ["split", "moved"]);
    assert_eq!(kinds("req:greeting/fr-002#1"), ["split", "moved"]);
    assert_eq!(kinds("greeting"), ["split", "moved"]);
    // the way of the other part is not its history
    assert_eq!(kinds("greeting/fr-003"), ["split"]);
    assert_eq!(kinds("greeting/fr-001"), [""; 0]);

    let gone = project.run(&["query", "greeting/fr-002"]);
    gone.assert_code(0);
    let expected = format!(
        "req:greeting/fr-002 does not exist any more.\n\n\
         History, as it was recorded\n  \
         • req:greeting/fr-002#1 was split into req:greeting/fr-003#1, req:greeting/fr-004#1  {CHANGES}:2\n      \
         because: The page and the title fail apart (Ada)\n  \
         • req:greeting/fr-004#1 moved to req:escaping/fr-002#1  specs/002-escaping/changes.toml:2\n"
    );
    assert!(gone.stdout().starts_with(&expected), "{gone}");
    project.run(&["query", "greeting/fr-044"]).assert_code(2);
}

#[test]
fn a_history_starts_with_the_earliest_record() {
    let project = repository();
    let old = "req:greeting/fr-002#1";
    let [second, third] = ["req:greeting/fr-002#2", "req:greeting/fr-002#3"];
    let deprecated = record("deprecated", &[old], &[]);
    let first = record("split", &[old], &[second, "req:greeting/fr-003#1"]);
    let next = record("split", &[second], &[third, "req:greeting/fr-004#1"]);
    let last = record(
        "moved",
        &["req:greeting/fr-004#1"],
        &["req:escaping/fr-002#1"],
    );
    // whatever the order in the file is
    for text in [
        [&deprecated, &first, &next, &last],
        [&last, &next, &first, &deprecated],
    ] {
        project.write(CHANGES, text.map(String::as_str).concat());
        for name in ["greeting", "greeting/fr-002", "escaping/fr-002"] {
            let report = json_of(&project, &["query", name]);
            let history = report["history"].as_array().unwrap().iter();
            let from: Vec<_> = history
                .map(|record| (record["type"].as_str().unwrap(), &record["from"][0]))
                .collect();
            let expected = [
                ("deprecated", &json!(old)),
                ("split", &json!(old)),
                ("split", &json!(second)),
                ("moved", &json!("req:greeting/fr-004#1")),
            ];
            assert_eq!(from[..], expected[4 - from.len()..], "{name}");
            assert!(from.len() >= 3, "{name}");
        }
    }
}

// [test:lifecycle/fr-006#1]
mod the_lint {
    use super::*;

    const OLD: &str = "req:greeting/fr-002#1";
    const NEW: &str = "req:greeting/fr-003#1";

    #[test]
    fn finds_requirements_that_never_existed() {
        let project = split();
        for (from, to, message) in [
            (
                ["req:greeting/fr-02#1"],
                NEW,
                "req:greeting/fr-02#1 never existed in the history",
            ),
            (
                ["req:greeting/fr-002#4"],
                NEW,
                "req:greeting/fr-002#4 never existed in the history",
            ),
            (
                [OLD],
                "req:greeting/fr-044#1",
                "there is no requirement req:greeting/fr-044#1",
            ),
            (
                [OLD],
                "req:greeting/fr-003#2",
                "the requirement is req:greeting/fr-003#1",
            ),
        ] {
            project.write(CHANGES, record("replaced", &from, &[to]));
            assert_finding(&project, "broken-change", 2, message);
            project.run(&["lint"]).assert_code(1);
        }
        // A new revision of the successor changes nothing.
        project.write(CHANGES, SPLIT);
        edit(&project, SPEC, "fr-003#1", "fr-003#2");
        assert_eq!(findings(&project), []);
        // Its own end needs a record.
        without(&project, SPEC, "req:greeting/fr-004#1");
        assert_finding(
            &project,
            "broken-change",
            2,
            "no record says what became of it",
        );
    }

    #[test]
    fn takes_no_sample_for_a_requirement() {
        let project = repository();
        let sample = "`req:greeting/fr-020#1`";
        let notes = format!("# Notes\n\n```markdown\n{sample}\n```\n\n<!--\n{sample}\n-->\n");
        project.write("notes.md", notes);
        commit(&project);
        std::fs::remove_file(project.path().join("notes.md")).unwrap();
        project.write(
            CHANGES,
            record("withdrawn", &["req:greeting/fr-020#1"], &[]),
        );
        assert_finding(&project, "broken-change", 2, "never existed in the history");
    }

    #[test]
    fn knows_the_revisions_of_a_deprecated_requirement() {
        let project = repository();
        edit(&project, SPEC, "greeting/fr-002#1", "greeting/fr-002#3");
        // The present one needs no commit, and an earlier one was committed.
        for id in ["req:greeting/fr-002#3", OLD] {
            project.write(CHANGES, record("deprecated", &[id], &[]));
            assert_eq!(findings(&project), []);
        }
        for (id, message) in [
            ("req:greeting/fr-002#2", "never existed in the history"),
            (
                "req:greeting/fr-002#4",
                "the requirement is req:greeting/fr-002#3",
            ),
        ] {
            project.write(CHANGES, record("deprecated", &[id], &[]));
            assert_finding(&project, "broken-change", 2, message);
        }
    }

    #[test]
    fn finds_an_id_that_is_used_again() {
        let project = split();
        add(&project, SPEC, "req:greeting/fr-002#7", "greet in Latin");
        assert_finding(&project, "reused-id", 2, "req:greeting/fr-002#7 is defined");

        // One part can keep the ID, with a new revision.
        let project = repository();
        edit(&project, SPEC, "greeting/fr-002#1", "greeting/fr-002#2");
        add(&project, SPEC, NEW, "have a title");
        project.write(
            CHANGES,
            record("split", &[OLD], &["req:greeting/fr-002#2", NEW]),
        );
        assert_eq!(findings(&project), []);
        project.write(CHANGES, record("split", &[OLD], &[OLD, NEW]));
        assert_finding(&project, "broken-change", 2, "needs a higher revision");
    }

    #[test]
    fn finds_two_ends_and_circles() {
        let project = split();
        let twice = record("withdrawn", &[OLD], &[]);
        project.write(CHANGES, format!("{SPLIT}{twice}"));
        assert_finding(
            &project,
            "broken-change",
            8,
            &format!("{CHANGES}:2 already says what became of {OLD}"),
        );

        commit(&project);
        without(&project, SPEC, NEW);
        let back = record("moved", &[NEW], &["req:greeting/fr-005#1"]);
        let again = record("moved", &["req:greeting/fr-005#1"], &[OLD]);
        add(&project, SPEC, "req:greeting/fr-005#1", "greet");
        commit(&project);
        without(&project, SPEC, "req:greeting/fr-005#1");
        project.write(CHANGES, format!("{SPLIT}{back}{again}"));
        let circle = "in a circle: req:greeting/fr-002 → req:greeting/fr-003 → req:greeting/fr-005 → req:greeting/fr-002";
        assert_finding(&project, "broken-change", 2, circle);
    }
}

// [test:lifecycle/fr-007#1]
#[test]
fn an_incomplete_history_is_no_proof() {
    let project = split();
    project.write(CHANGES, SPLIT.replace("fr-002#1", "fr-022#1"));
    assert_eq!(findings(&project)[0].0, "broken-change");
    commit(&project);
    project.write(CHANGES, SPLIT);
    commit(&project);

    let url = format!("file://{}", project.path().display());
    let clone = Sandbox::new();
    git(&clone, &["clone", "--quiet", "--depth", "1", &url, "."]);
    let [(rule, severity, line, message)] = &findings(&clone)[..] else {
        panic!("not one finding");
    };
    assert_eq!(
        (rule.as_str(), severity.as_str(), *line),
        ("unknown-history", "warning", 2)
    );
    assert!(message.contains("git fetch --unshallow"), "{message}");
    clone.run(&["lint"]).assert_code(0);
    clone.run(&["--profile", "ci", "lint"]).assert_code(1);
    git(&clone, &["fetch", "--quiet", "--unshallow"]);
    assert_eq!(findings(&clone), []);

    // a project without Git
    std::fs::remove_dir_all(clone.path().join(".git")).unwrap();
    let found = findings(&clone);
    assert_eq!(found[0].0, "unknown-history");
    assert!(found[0].3.contains("there is no Git history"), "{found:?}");
}

// [test:lifecycle/fr-008#1]
#[test]
fn a_deprecated_requirement_stays_in_force() {
    let project = repository();
    let old = "req:greeting/fr-002#1";
    let deprecated = record("deprecated", &[old], &["req:greeting/fr-001#1"]);
    project.write(CHANGES, &deprecated);
    assert_eq!(findings(&project), []);
    project.run(&["trace"]).assert_code(0);
    let query = project.run(&["query", "greeting/fr-002"]);
    let text = format!("  • {old} is deprecated, use req:greeting/fr-001#1  {CHANGES}:2\n");
    assert!(query.stdout().contains(&text), "{query}");
    let shown = review(&project);
    let part = "It stays in force, with its code and tests, until a record ends it.";
    assert!(shown.stdout().contains(part), "{shown}");

    // its code still counts, and so does the lack of it
    edit(
        &project,
        "packages/greeting/src/index.ts",
        "impl:greeting/fr-002#1",
        "removed",
    );
    project.run(&["trace"]).assert_code(1);

    without(&project, SPEC, old);
    assert_finding(&project, "broken-change", 2, "record what became of it");
    let end = record("withdrawn", &[old], &[]);
    project.write(CHANGES, format!("{deprecated}{end}"));
    assert_eq!(findings(&project), []);
}
