//! `specknit export`: documents that say nothing about where they come from.

mod common;

use std::collections::BTreeMap;
use std::path::Path;

use common::example::edit;
use common::rewrite::{
    CONTRACT, EVIDENCE, SCENARIOS, SPEC, decide, remove, requirement, target, workspace,
};
use common::{CliResult, Sandbox};
use specknit::runners::RUNNERS;
use specknit::testing::Project;
use specknit::testing::config::{Config, Profile};
use specknit::testing::export::{Handoff, Request, prepare, write};

const CONFIG: &str = "specknit.toml";
const ADR: &str = ".specify/memory/adr";

fn preview(project: &Sandbox) -> CliResult {
    project.run(&["export", "--spec-only", "--preview", "--json"])
}

/// The documents of a clean preview, by path.
#[track_caller]
fn documents(project: &Sandbox) -> BTreeMap<String, String> {
    let result = preview(project);
    result.assert_code(0);
    let report = result.json();
    let documents = report["documents"].as_array().unwrap().iter();
    let text = |value: &serde_json::Value| value.as_str().unwrap().to_string();
    documents
        .map(|d| (text(&d["path"]), text(&d["text"])))
        .collect()
}

/// The export is blocked, and one of the reasons has this text.
#[track_caller]
fn assert_blocked(project: &Sandbox, reason: &str) {
    let result = preview(project);
    result.assert_code(1);
    let report = result.json();
    let findings = report["findings"].as_array().unwrap();
    let messages = findings
        .iter()
        .map(|f| f["file"].to_string() + &f["message"].to_string());
    let messages: Vec<String> = messages.map(|m| m.replace('\\', "")).collect();
    assert!(
        messages.iter().any(|m| m.contains(reason)),
        "{reason}: {messages:#?}"
    );
}

/// The handoff, for what comes after the confirmation of a person.
fn prepared(project: &Sandbox) -> (Project, Handoff) {
    let project = Project::at(project.path());
    let config = Config::load(&project, Profile::Local, RUNNERS).unwrap();
    let handoff = prepare(&Request {
        project: &project,
        baseline: None,
        aliases: config.export.aliases.as_deref(),
        policy: None,
    });
    (project, handoff.unwrap())
}

fn files(dir: &Path) -> Vec<String> {
    let mut open = vec![dir.to_path_buf()];
    let mut files = Vec::new();
    while let Some(current) = open.pop() {
        for entry in std::fs::read_dir(current).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                open.push(path);
            } else {
                files.push(
                    path.strip_prefix(dir)
                        .unwrap()
                        .to_str()
                        .unwrap()
                        .to_string(),
                );
            }
        }
    }
    files.sort();
    files
}

fn accept(project: &Sandbox, number: &str, title: &str) {
    project.write(
        format!("{ADR}/{number}.md"),
        format!("# {title}\n\n**Status** Accepted\n\n**Scope** Everything\n\n## Decision\n\nIt is decided.\n"),
    );
}

// [test:export/fr-001#1]
mod the_files {
    use super::*;

    #[test]
    fn are_those_of_the_target() {
        let project = target();
        let dir = "specs/001-registration";
        for name in ["plan.md", "tasks.md", "reviews.json", "checklists/ux.md"] {
            project.write(format!("{dir}/{name}"), "Larkspur");
        }
        project.write(
            ".specify/memory/stack.md",
            "# Stack\n\nLarkspur uses React.\n",
        );
        project.write(
            ".specify/memory/constitution.md",
            "# Constitution\n\nPages load within a second.\n",
        );
        accept(&project, "0002-use-elixir", "ADR-0002 — Use Elixir");
        project.write(
            format!("{ADR}/0001-keep-react.md"),
            "# ADR-0001 — Keep React\n\n**Status** Rejected\n",
        );
        let documents = documents(&project);
        assert_eq!(
            documents.keys().collect::<Vec<_>>(),
            [
                ".specify/memory/adr/0001-use-elixir.md",
                ".specify/memory/constitution.md",
                CONTRACT,
                "specs/001-registration/edges.md",
                SCENARIOS,
                SPEC,
                "specs/002-sign-in/spec.md",
            ]
        );
        let text = &documents[".specify/memory/adr/0001-use-elixir.md"];
        assert!(text.starts_with("# ADR-0001 — Use Elixir"), "{text}");
        let left_out = preview(&project).json()["left_out"].to_string();
        for name in ["plan.md", "checklists", "0001-keep-react.md", "stack.md"] {
            assert!(left_out.contains(name), "{name}: {left_out}");
        }
    }

    #[test]
    fn nothing_unexpected_goes_along() {
        for name in [
            "specs/001-registration/contracts/api.yaml",
            "specs/001-registration/contracts/form.png",
            "specs/001-registration/notes.md",
            "specs/README.md",
        ] {
            let project = target();
            project.write(name, "text");
            assert_blocked(&project, name);
        }
    }

    #[cfg(unix)]
    #[test]
    fn links_are_refused() {
        for name in ["contracts/more.md", "plan.md"] {
            let project = target();
            let link = project.path().join("specs/001-registration").join(name);
            std::os::unix::fs::symlink(project.path().join(EVIDENCE), link).unwrap();
            assert_blocked(&project, "it is a symbolic link");
        }
    }
}

// [test:export/fr-002#1]
mod the_numbers {
    use super::*;

    #[test]
    fn do_not_tell_what_was_there() {
        let project = target();
        edit(
            &project,
            SPEC,
            "optional referral code.",
            "optional referral code, see FR-004 and `test:registration/fr-004-keeps-input`.",
        );
        let documents = documents(&project);
        let spec = &documents[SPEC];
        for part in [
            "`req:registration/fr-002#1`\n\nPasswords must contain at least 12 characters.",
            "#### FR-003: Required fields\n\n`req:registration/fr-003#1`",
            "test:registration/fr-003-keeps-input\n",
            "#### FR-004: Referral code\n\n`req:registration/fr-004#1`",
            "see FR-003 and `test:registration/fr-003-keeps-input`",
        ] {
            assert!(spec.contains(part), "{part}\n{spec}");
        }
        assert!(!spec.contains("fr-005") && !spec.contains("#2"), "{spec}");
        assert!(
            documents[CONTRACT]
                .contains("See FR-003 in [the specification](../spec.md#fr-003-required-fields)")
        );
        assert!(
            documents[SCENARIOS]
                .contains("| FR-003 | contracts/registration.md | test:registration/fr-003 |")
        );
        let other = &documents["specs/002-sign-in/spec.md"];
        assert!(other.contains("like `req:registration/fr-003`."), "{other}");
        assert!(other.contains("req:registration/fr-003#*"), "{other}");
    }

    #[test]
    fn features_are_numbered_anew() {
        let project = target();
        let root = project.path().join("specs");
        std::fs::rename(root.join("001-registration"), root.join("007-registration")).unwrap();
        std::fs::rename(root.join("002-sign-in"), root.join("009-sign-in")).unwrap();
        edit(
            &project,
            "specs/009-sign-in/spec.md",
            "Signing in",
            "See [there](../007-registration/spec.md#fr-004-required-fields). Signing in",
        );
        let documents = documents(&project);
        let text = &documents["specs/002-sign-in/spec.md"];
        assert!(
            text.contains("(../001-registration/spec.md#fr-003-required-fields)"),
            "{text}"
        );
    }

    #[test]
    fn a_reference_cannot_lead_outside() {
        for (text, reason) in [
            ("as in FR-003", "FR-003 is not part"), // its number belongs to another one afterwards
            ("as in `req:registration/fr-003`", "fr-003 is not part"),
            ("as in `req:billing/fr-001`", "billing/fr-001 is not part"),
            ("as in ADR-0001", "ADR-0001 is not part"),
            ("as [planned](plan.md)", "plan.md leaves the export"),
            (
                "as [seen](../../.specify/extraction/evidence.md)",
                "leaves the export",
            ),
            (
                "as [said](contracts/registration.md#limits)",
                "no heading #limits",
            ),
            (
                "as [shown][there]\n\n[there]: tasks.md",
                "tasks.md leaves the export",
            ),
        ] {
            let project = target();
            project.write("specs/001-registration/plan.md", "# Plan\n");
            edit(
                &project,
                SPEC,
                "optional referral code.",
                &format!("optional referral code, {text}"),
            );
            assert_blocked(&project, reason);
        }
    }

    #[test]
    fn a_need_for_an_earlier_revision_is_open() {
        let project = target();
        edit(
            &project,
            "specs/002-sign-in/spec.md",
            "fr-004#*",
            "fr-002#1",
        );
        assert_blocked(&project, "which has another revision");
    }
}

// [test:export/fr-003#1]
#[test]
fn the_history_stays() {
    let project = target();
    let documents = documents(&project);
    let all: String = documents.into_values().collect();
    for word in [
        "Larkspur",
        "Feature Branch",
        "Created",
        "Status**",
        "Input",
        "as it is today",
        "Clarifications",
        "Ada",
        "megabyte",
        "small screen",
        "before, after",
        "at least 8",
        "Fax",
        "fax",
    ] {
        assert!(!all.contains(word), "{word}\n{all}");
    }
    // what is left out may name what is not exported
    edit(
        &project,
        SPEC,
        "Larkspur never used it.",
        "No, see FR-003 and [the plan](./plan.md).",
    );
    edit(
        &project,
        SPEC,
        "as it is today",
        "with FR-003 as it is today",
    );
    self::documents(&project);
    // the receiver can go on with the edge cases
    let received = Sandbox::new();
    for (path, text) in prepared(&project)
        .1
        .documents
        .into_iter()
        .map(|d| (d.path, d.text))
    {
        received.write(path, text);
    }
    received.run(&["init"]).assert_code(0);
    let edges = received
        .run(&["edges", "--feature", "registration", "--json"])
        .json();
    assert_eq!(edges["needs_another_look"], 0, "{edges}");
    received.run(&["lint"]).assert_code(0);
}

// [test:export/fr-004#1]
mod a_private_name {
    use super::*;

    #[test]
    fn blocks_wherever_it_is() {
        let project = target();
        project.write(
            "specs/001-registration/contracts/larkspur-api.md",
            "# API\n",
        );
        assert_blocked(&project, "the name of the file contains");

        for (file, text) in [
            (CONTRACT, "\n<!-- from LARKSPUR -->\n"),
            (
                CONTRACT,
                "\nSee [the API](https://api.larkspur.example/v1).\n",
            ),
            (CONTRACT, "\n```json\n{ \"larkspurId\": 1 }\n```\n"),
            (SPEC, "\nLike Lark**spur**.\n"),
            (SPEC, "\nIt calls `validate_registration`.\n"),
            (SPEC, "\nSee register-form.tsx.\n"),
        ] {
            let project = target();
            let before = project.read(file);
            project.write(file, before + text);
            assert_blocked(&project, "it contains");
        }
    }

    #[test]
    fn has_to_be_configured() {
        let project = target();
        project.write(CONFIG, "");
        assert_blocked(&project, "`aliases` of [export]");
        project.write(CONFIG, "[export]\naliases = [\"--\"]\n");
        assert_blocked(&project, "nothing to search for");
        project.write(CONFIG, "[export]\naliases = []\n");
        documents(&project);
    }
}

// [test:export/fr-005#1]
#[test]
fn a_predecessor_is_not_mentioned() {
    let project = target();
    edit(
        &project,
        SPEC,
        "at least 12 characters.",
        "at least 12 characters, unlike the old site.",
    );
    assert_blocked(&project, "old site");

    let project = target();
    edit(
        &project,
        SPEC,
        "at least 12 characters.",
        "at least 12 characters, no longer 11. See https://example.com.",
    );
    let result = preview(&project);
    result.assert_code(0);
    let hints = result.json()["hints"].to_string();
    assert!(
        hints.contains("no longer") && hints.contains("https://example.com"),
        "{hints}"
    );
}

// [test:export/fr-006#1]
#[test]
fn only_text_is_handed_over() {
    for (text, reason) in [
        ("```python\ndef register(): pass\n```", "code is not part"),
        ("```pseudocode\nif empty then fail\n```", "code is not part"),
        ("<!-- to do -->", "a comment is hidden"),
        ("![form](https://example.com/form.png)", "an image"),
        ("<a href=\"x\">x</a>", "is HTML"),
        ("zero\u{200b}width", "invisible character"),
    ] {
        let project = target();
        let before = project.read(CONTRACT);
        project.write(CONTRACT, format!("{before}\n{text}\n"));
        assert_blocked(&project, reason);
    }
}

// [test:export/fr-007#1]
mod something_undecided {
    use super::*;

    #[test]
    fn blocks_the_export() {
        for (file, from, to, reason) in [
            (
                SPEC,
                "optional referral code.",
                "[NEEDS CLARIFICATION: which?]",
                "NEEDS CLARIFICATION",
            ),
            (SCENARIOS, "| yes | FR-001", "| ? | FR-001", "is undecided"),
            (
                "specs/001-registration/edges.md",
                "| accepted | It",
                "| open | It",
                "is undecided",
            ),
            (
                EVIDENCE,
                "| approved | Confirmed",
                "| open | Confirmed",
                "fr-001 is not approved",
            ),
        ] {
            let project = target();
            edit(&project, file, from, to);
            assert_blocked(&project, reason);
        }
    }

    #[test]
    fn a_loss_blocks_until_it_is_restored_or_decided() {
        let project = target();
        let complete = project.read(SPEC);
        remove(&project, 4);
        assert_blocked(
            &project,
            "FR-004: Required fields is missing without a decision",
        );
        project.write(SPEC, complete);
        documents(&project);
    }

    #[test]
    fn a_protected_document_needs_its_signature() {
        let project = target();
        let config = project.read(CONFIG);
        // the public key in the documentation of minisign
        let signer = "RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
        project.write(
            CONFIG,
            format!(
                "{config}\n[approvals]\nenabled = true\nproject = \"p\"\nkeys = {{ ada = \"{signer}\" }}\n\
                 rules = [{{ paths = [\"specs/*/spec.md\"], signers = [\"ada\"] }}]\n"
            ),
        );
        assert_blocked(&project, "it is not approved");
    }

    #[test]
    fn several_baselines_need_a_choice() {
        let project = target();
        std::fs::remove_dir_all(project.path().join(".specify/extraction")).unwrap();
        project
            .run(&["baseline", "create", "second"])
            .assert_code(0);
        let result = preview(&project);
        result.assert_code(2);
        assert!(result.stderr().contains("original, second"), "{result}");
        let args = [
            "export",
            "--spec-only",
            "--preview",
            "--baseline",
            "original",
        ];
        project.run(&args).assert_code(0);
    }
}

// [test:export/fr-008#1]
#[test]
fn the_preview_shows_all_of_it() {
    let project = target();
    let text = project.run(&["export", "--spec-only", "--preview"]);
    text.assert_code(0);
    for part in [
        "at least 12 characters",
        "Not part of it",
        "Look at these places",
        "Nothing was written",
    ] {
        assert!(text.stdout().contains(part), "{part}: {text}");
    }
}

// [test:export/fr-011#1]
#[cfg(unix)]
#[test]
fn only_a_person_confirms_it() {
    let project = target();
    let parent = Sandbox::new();
    let out = parent.path().join("handoff");
    // In a session of its own, the command has no terminal, like an agent.
    let binary = env!("CARGO_BIN_EXE_specknit");
    let args = [
        binary,
        "export",
        "--spec-only",
        "--out",
        out.to_str().unwrap(),
    ];
    if std::process::Command::new("setsid")
        .arg("true")
        .status()
        .is_ok()
    {
        let result = project.run_program("setsid", &[&["--wait"][..], &args].concat());
        result.assert_code(2);
        assert!(result.stderr().contains("a person has to run"), "{result}");
    }
    assert!(files(parent.path()).is_empty());
    project
        .run(&["export", "--spec-only", "--out", "x", "--yes"])
        .assert_code(2);
    project.run(&["export", "--preview"]).assert_code(2);
    project.run(&["export", "--spec-only"]).assert_code(2);
}

// [test:export/fr-009#1]
mod the_directory {
    use super::*;

    #[test]
    fn appears_completely_or_not_at_all() {
        let project = target();
        let parent = Sandbox::new();
        let out = parent.path().join("handoff");
        let (root, handoff) = prepared(&project);
        write(&root, &handoff, &out).unwrap();
        let documents: Vec<String> = documents(&project).into_keys().collect();
        assert_eq!(
            files(parent.path()),
            documents
                .iter()
                .map(|d| format!("handoff/{d}"))
                .collect::<Vec<_>>()
        );
        assert!(
            write(&root, &handoff, &out).is_err(),
            "it is not empty any more"
        );

        let empty = parent.path().join("empty");
        std::fs::create_dir(&empty).unwrap();
        write(&root, &handoff, &empty).unwrap();
        assert_eq!(files(&empty), documents);

        remove(&project, 1);
        let (root, broken) = prepared(&project);
        let out = parent.path().join("broken");
        assert!(write(&root, &broken, &out).is_err());
        let result = project.run(&["export", "--spec-only", "--out", out.to_str().unwrap()]);
        result.assert_code(1);
        assert!(!out.exists());
        assert_eq!(
            std::fs::read_dir(parent.path()).unwrap().count(),
            2,
            "nothing is left behind"
        );
    }

    #[test]
    fn is_new_and_outside() {
        let project = target();
        let parent = Sandbox::new();
        parent.write("full/a", "");
        parent.write("file", "");
        let outside = |name: &str| parent.path().join(name).to_str().unwrap().to_string();
        for (out, reason) in [
            ("handoff".to_string(), "inside of this repository"),
            (outside("full"), "it is not empty"),
            (outside("file"), "not a directory"),
            (outside("no/such"), "the directory above it does not exist"),
        ] {
            let result = project.run(&["export", "--spec-only", "--out", &out]);
            result.assert_code(2);
            assert!(result.stderr().contains(reason), "{result}");
        }
    }
}

// [test:export/fr-010#1]
mod the_check_in_isolation {
    use super::*;

    fn received() -> Sandbox {
        let source = target();
        let received = Sandbox::new();
        for document in prepared(&source).1.documents {
            received.write(document.path, document.text);
        }
        received
    }

    #[test]
    fn needs_nothing_but_the_documents() {
        let received = received();
        let result = received.run(&["export", "check", "--json"]);
        result.assert_code(0);
        let report = result.json();
        assert_eq!(report["ready"], true);
        assert_eq!(report["implementation"], "not evaluated");
        assert_eq!(report["requirements"]["001-registration"], 4);
        // there is no code, and the trace says so as always
        received.run(&["trace"]).assert_code(1);
    }

    #[test]
    fn finds_what_is_wrong() {
        for (file, text, reason) in [
            ("src/main.rs", "fn main() {}", "it is no document"),
            (
                "specs/001-registration/plan.md",
                "# Plan",
                "it is no document",
            ),
            (
                "specs/003-empty/spec.md",
                "# Empty\n",
                "the feature has no requirement",
            ),
            (
                CONTRACT,
                "# A\n\nSee `req:x/fr-001`.\n",
                "req:x/fr-001 does not exist",
            ),
            (
                CONTRACT,
                "# A\n\n## Errors\n\n[a](../../../b.md)\n",
                "is broken",
            ),
            (CONTRACT, "# A\n", "no heading #errors"),
        ] {
            let received = received();
            received.write(file, text);
            let result = received.run(&["export", "check"]);
            result.assert_code(1);
            assert!(result.stdout().contains(reason), "{reason}: {result}");
            assert!(result.stdout().contains("Documents: not ready"), "{result}");
        }
        let empty = Sandbox::new();
        empty.run(&["export", "check"]).assert_code(1);
        empty.run(&["export", "check", "missing"]).assert_code(2);
    }
}

/// The example of issue 80, from the baseline to the handoff.
#[test]
fn a_rewrite_from_the_baseline_to_the_handoff() {
    let project = workspace();
    project
        .run(&["baseline", "create", "original"])
        .assert_code(0);
    edit(
        &project,
        SPEC,
        "registration/fr-002#1",
        "registration/fr-002#2",
    );
    edit(
        &project,
        SPEC,
        "at least 8 characters",
        "at least 12 characters",
    );
    let complete = project.read(SPEC);
    remove(&project, 3);
    remove(&project, 4);
    let added = requirement(
        5,
        "Referral code",
        "The form MUST accept an optional referral code.",
    );
    project.write(SPEC, project.read(SPEC) + &added);
    decide(
        &project,
        "| registration/fr-003 | | removed | | Nobody sends a fax | Ada | not observable |",
    );
    project
        .run(&["baseline", "diff", "original"])
        .assert_code(1);
    assert_blocked(
        &project,
        "FR-004: Required fields is missing without a decision",
    );

    project.write(SPEC, complete + &added);
    remove(&project, 3);
    project
        .run(&["baseline", "diff", "original"])
        .assert_code(0);
    let (root, handoff) = prepared(&project);
    let parent = Sandbox::new();
    write(&root, &handoff, &parent.path().join("handoff")).unwrap();
    drop(project); // the analysis is gone

    parent
        .run_in("handoff", &["export", "check"])
        .assert_code(0);
    let spec = parent.read(format!("handoff/{SPEC}"));
    assert!(
        spec.contains("Passwords must contain at least 12 characters."),
        "{spec}"
    );
    for word in ["8", "fr-002#2", "fax", "Larkspur", "baseline", "original"] {
        assert!(!spec.contains(word), "{word}: {spec}");
    }
}
