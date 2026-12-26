//! `specknit adoption`, and what the gate makes of the record.

mod common;

use std::collections::BTreeSet;
use std::fs;

use common::example::{edit, example, git};
use common::report::Report;
use common::{CliResult, Sandbox, tag};
use serde_json::{Value, json};

const RECORD: &str = ".specify/adoption.json";
const CONFIG: &str = "specknit.toml";
const SPEC: &str = "specs/001-shop/spec.md";
const OLD: [&str; 2] = ["src/help.ts", "src/pay.ts"];

/// Two files that are older than specknit, and their record.
fn existing() -> Sandbox {
    let project = Sandbox::new();
    for file in OLD {
        project.write(file, "export const old = 1;\n");
    }
    project.run(&["init", "--existing"]).assert_code(0);
    record(&project, &[]).assert_code(0);
    project
}

fn record(project: &Sandbox, args: &[&str]) -> CliResult {
    project.run(&[&["adoption", "record", "--json"], args].concat())
}

fn recorded(project: &Sandbox) -> Value {
    let text = fs::read_to_string(project.path().join(RECORD)).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn recorded_files(project: &Sandbox) -> Vec<String> {
    let record = recorded(project);
    record["files"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect()
}

/// A requirement for paying, and its tag.
fn specify(project: &Sandbox, revision: usize) {
    project.write(
        SPEC,
        format!(
            "# Shop\n\n#### FR-001: Pay\n\n`req:shop/fr-001#{revision}`\n\nThe shop MUST charge the card.\n\nNeeds: impl\n"
        ),
    );
    let code = tag(&format!("impl:shop/fr-001#{revision}")) + "export const old = 1;\n";
    project.write("src/pay.ts", code);
}

/// The codes and the files of what the gate finds.
fn findings(project: &Sandbox, args: &[&str]) -> BTreeSet<(String, String)> {
    let result = project.run(&[&["gate", "--json"], args].concat());
    let report = result.json();
    let found = report["findings"].as_array().unwrap().iter();
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let found: BTreeSet<_> = found
        .map(|finding| (text(&finding["code"]), text(&finding["file"])))
        .collect();
    assert_eq!(found.is_empty(), result.code() == 0, "{result}");
    found
}

fn found(code: &str, file: &str) -> BTreeSet<(String, String)> {
    BTreeSet::from([(code.to_string(), file.to_string())])
}

// [test:adoption/fr-001#1]
#[test]
fn the_record_is_the_same_on_another_computer() {
    let [first, second] = [existing(), existing()];
    let read = |project: &Sandbox| fs::read_to_string(project.path().join(RECORD)).unwrap();
    assert_eq!(read(&first), read(&second));
    assert_eq!(recorded_files(&first), OLD);
    for file in OLD {
        let lines = read(&first);
        assert_eq!(lines.lines().filter(|line| line.contains(file)).count(), 1);
    }
    let before = read(&first);
    record(&first, &[]).assert_code(0);
    assert_eq!(read(&first), before);
}

// [test:adoption/fr-002#1]
mod a_file_without_a_requirement {
    use super::*;

    #[test]
    fn is_excused_while_it_is_the_recorded_one() {
        let project = existing();
        assert_eq!(findings(&project, &[]), BTreeSet::new());
        project.write(OLD[0], "export const old = 1;\r\n");
        assert_eq!(findings(&project, &[]), BTreeSet::new());
        project.write(OLD[0], "export const old = 2;\n");
        assert_eq!(findings(&project, &[]), found("adoption.untraced", OLD[0]));
        edit(&project, CONFIG, "new-and-changed", "new");
        assert_eq!(findings(&project, &[]), BTreeSet::new());
    }

    #[test]
    fn fails_if_it_is_new_or_renamed() {
        let project = existing();
        project.write("src/new.ts", "export const now = 1;\n");
        assert_eq!(
            findings(&project, &[]),
            found("adoption.untraced", "src/new.ts")
        );
        fs::remove_file(project.path().join("src/new.ts")).unwrap();

        let [from, to] = [OLD[0], "src/faq.ts"].map(|file| project.path().join(file));
        fs::rename(from, to).unwrap();
        let mut expected = found("adoption.untraced", "src/faq.ts");
        expected.extend(found("adoption.closed", RECORD));
        assert_eq!(findings(&project, &[]), expected);
    }
}

// [test:adoption/fr-003#1]
mod the_gate {
    use super::*;

    #[test]
    fn ignores_the_record_without_the_setting() {
        let project = existing();
        project.write("src/new.ts", "export const now = 1;\n");
        project.write(CONFIG, "");
        assert_eq!(findings(&project, &[]), BTreeSet::new());
    }

    #[test]
    fn needs_a_record_that_it_can_read() {
        let project = existing();
        for broken in [
            Some("{"),
            Some(r#"{"version":2,"files":{},"requirements":{}}"#),
            None,
        ] {
            match broken {
                Some(text) => project.write(RECORD, text),
                None => fs::remove_file(project.path().join(RECORD)).unwrap(),
            }
            let result = project.run(&["gate"]);
            let report = result.assert_code(2).stdout();
            assert!(report.contains("adoption.unusable"), "{result}");
        }
    }

    #[test]
    fn sees_every_file_also_with_a_base() {
        let project = existing();
        git(&project, &["init", "--quiet", "--initial-branch=main"]);
        project.write("src/new.ts", "export const now = 1;\n");
        common::example::commit(&project);
        let found_since = findings(&project, &["--base", "main"]);
        assert_eq!(found_since, found("adoption.untraced", "src/new.ts"));
    }

    #[test]
    fn excuses_what_the_policy_misses_for_the_recorded_revision() {
        let project = existing();
        specify(&project, 1);
        record(&project, &[]).assert_code(0);
        edit(&project, CONFIG, "basic", "standard");
        let codes = |project: &Sandbox| -> BTreeSet<String> {
            findings(project, &[])
                .into_iter()
                .map(|(code, _)| code)
                .collect()
        };
        let missing = ["policy.scenarios", "policy.tests"].map(str::to_string);
        assert_eq!(codes(&project), BTreeSet::from(missing.clone()));

        record(&project, &["--accept-new"]).assert_code(0);
        assert_eq!(
            recorded(&project)["requirements"],
            json!({"req:shop/fr-001#1": ["tests", "scenarios"]})
        );
        assert_eq!(codes(&project), BTreeSet::new());
        let explained = project.run(&["explain", "shop/fr-001"]);
        assert!(explained.stdout().contains("recorded gap"), "{explained}");

        specify(&project, 2);
        let mut expected = BTreeSet::from(missing);
        expected.insert("adoption.closed".to_string());
        assert_eq!(codes(&project), expected);
    }

    #[test]
    fn never_excuses_a_defect_of_the_trace() {
        let project = existing();
        specify(&project, 1);
        edit(&project, "src/pay.ts", "fr-001#1", "fr-001#2");
        record(&project, &["--accept-new"]).assert_code(0);
        let codes: BTreeSet<String> = findings(&project, &[]).into_iter().map(|f| f.0).collect();
        assert!(
            codes.iter().any(|code| code.starts_with("trace.")),
            "{codes:?}"
        );
    }
}

// [test:adoption/fr-004#1]
mod the_record {
    use super::*;

    #[test]
    fn has_to_shrink_with_the_gaps() {
        let project = existing();
        specify(&project, 1);
        assert_eq!(findings(&project, &[]), found("adoption.closed", RECORD));
        record(&project, &[]).assert_code(0);
        assert_eq!(recorded_files(&project), [OLD[0]]);
        assert_eq!(findings(&project, &[]), BTreeSet::new());

        // a lost link does not come back into the record
        project.write("src/pay.ts", "export const old = 1;\n");
        fs::remove_file(project.path().join(SPEC)).unwrap();
        assert_eq!(findings(&project, &[]), found("adoption.untraced", OLD[1]));
        record(&project, &[]).assert_code(1);
        assert_eq!(recorded_files(&project), [OLD[0]]);
    }

    #[test]
    fn stays_as_it_is_if_a_document_cannot_be_read() {
        let project = existing();
        specify(&project, 1);
        let before = recorded(&project);
        project.write("specs/001-shop/scenarios.md", "# Scenarios\n");
        record(&project, &[]).assert_code(2);
        assert_eq!(recorded(&project), before);
    }

    #[test]
    fn grows_only_on_request() {
        let project = existing();
        project.write("src/new.ts", "export const now = 1;\n");
        project.write(OLD[0], "export const old = 2;\n");
        let before = recorded(&project);
        let report = record(&project, &[]);
        let added = &report.assert_code(1).json()["added"]["files"];
        assert_eq!(added, &json!([OLD[0], "src/new.ts"]));
        assert_eq!(recorded(&project), before);

        record(&project, &["--accept-new"]).assert_code(0);
        assert_eq!(recorded_files(&project), [OLD[0], "src/new.ts", OLD[1]]);
        assert_eq!(findings(&project, &[]), BTreeSet::new());
    }

    #[test]
    fn keeps_what_only_the_other_profile_demands() {
        let project = existing();
        specify(&project, 1);
        record(&project, &[]).assert_code(0);
        let settings = fs::read_to_string(project.path().join(CONFIG)).unwrap();
        project.write(
            CONFIG,
            settings + "[profiles.ci.policy]\nrequire_scenarios = true\n",
        );
        let ci = ["--profile", "ci", "adoption", "record", "--accept-new"];
        project.run(&ci).assert_code(0);
        let before = recorded(&project);
        record(&project, &[]).assert_code(0);
        assert_eq!(recorded(&project), before);
        assert_eq!(findings(&project, &[]), BTreeSet::new());
        project.run(&["--profile", "ci", "gate"]).assert_code(0);

        // A rule that only warns knows whether its gap is closed.
        let settings = fs::read_to_string(project.path().join(CONFIG)).unwrap();
        let warns = "[profiles.local.policy]\nrequire_scenarios = \"warning\"\n";
        project.write(CONFIG, settings + warns);
        record(&project, &[]).assert_code(0);
        assert_eq!(recorded(&project), before);
        project.write(
            "specs/001-shop/scenarios.md",
            "# Scenarios\n\n\
             | Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |\n\
             |---|---|---|---|---|---|---|---|\n\
             | It is paid | success | yes | FR-001 | | test:shop/fr-001 | | no |\n",
        );
        record(&project, &[]).assert_code(0);
        assert_eq!(recorded(&project)["requirements"], json!({}));
    }
}

// [test:adoption/fr-005#1]
// [test:adoption/fr-006#1]
#[test]
fn the_numbers_come_with_what_they_are_a_share_of() {
    let project = existing();
    let show = || project.run(&["adoption", "--json"]).assert_code(0).json();
    let now = show();
    assert_eq!(now["files"], json!({"count": 0, "of": 2, "percent": 0}));
    assert_eq!(now["traced"], json!({"count": 0, "of": 0, "percent": null}));

    specify(&project, 1);
    project.write("src/new.ts", "export const now = 1;\n");
    let now = show();
    assert_eq!(now["files"], json!({"count": 1, "of": 3, "percent": 33}));
    assert_eq!(now["traced"], json!({"count": 1, "of": 1, "percent": 100}));
    assert_eq!(now["tested"]["of"], 0);
    assert_eq!(now["closed"], json!([OLD[1]]));
    assert_eq!(now["unrecorded"]["files"], json!(["src/new.ts"]));
    let spec = fs::read_to_string(project.path().join(SPEC)).unwrap();
    project.write(SPEC, spec.replace("Needs: impl", "Needs: impl, test"));
    let test = tag("test:shop/fr-001#1") + "test(\"pays\", () => {});\n";
    project.write("src/pay.test.ts", test);
    assert_eq!(show()["tested"], json!(null));
    let result = project.run(&["adoption"]);
    let text = result.assert_code(0).stdout();
    assert!(text.contains("50%  2 of 4 files"), "{text}");
    assert!(text.contains("src/new.ts"), "{text}");
}

// [test:adoption/fr-007#1]
#[test]
fn the_setting_has_two_values_and_a_default() {
    let project = existing();
    project.write(OLD[0], "export const old = 2;\n");
    for (settings, code) in [
        ("[adoption]\n", 1),
        ("[adoption]\nmode = \"new-and-changed\"\n", 1),
        ("[adoption]\nmode = \"new\"\n", 0),
        ("[adoption]\nmode = \"all\"\n", 2),
        ("[profiles.ci.adoption]\nmode = \"new\"\n", 2),
    ] {
        project.write(CONFIG, settings);
        let result = project.run(&["gate"]);
        assert_eq!(result.code(), code, "{settings}: {result}");
    }
}

// [test:adoption/fr-008#1]
#[test]
fn init_turns_it_on_and_keeps_a_setting_that_is_there() {
    let project = Sandbox::new();
    let result = project.run(&["init", "--existing"]);
    let report = result.assert_code(0).stdout();
    assert!(report.contains("specknit adoption record"), "{result}");
    assert!(project.run(&["check"]).stdout().contains("new-and-changed"));

    let own = "policy = \"basic\"\n[adoption]\nmode = \"new\"\n";
    project.write(CONFIG, own);
    project.run(&["init", "--existing"]).assert_code(0);
    let settings = fs::read_to_string(project.path().join(CONFIG)).unwrap();
    assert_eq!(settings, own);
}

/// The commands of the guide, as they are in its blocks.
fn guide() -> Vec<String> {
    let guide = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/docs/guides/existing-project.md"
    );
    let guide = fs::read_to_string(guide).unwrap();
    let steps = guide.split("\n## ").nth(1).unwrap();
    let lines = steps.lines().map(str::trim);
    let commands = lines.map(|line| line.strip_prefix("- run: ").unwrap_or(line));
    let commands =
        commands.filter(|line| line.starts_with("specknit ") || line.starts_with("git "));
    commands.map(str::to_string).collect()
}

// [test:adoption/fr-009#1]
#[test]
fn the_guide_leads_from_an_existing_repository_to_a_check() {
    let project = example();
    for path in ["specs", ".specify"] {
        fs::remove_dir_all(project.path().join(path)).unwrap();
    }
    fs::remove_file(project.path().join(CONFIG)).unwrap();
    let untraced = project.run(&["untraced", "--json"]).json();
    let mut files = 0;
    for tagged in untraced["gaps"].as_array().unwrap() {
        files += 1;
        let path = project.path().join(tagged["file"].as_str().unwrap());
        let text = fs::read_to_string(&path).unwrap();
        let is_tag = |line: &&str| line.contains("// [impl:") || line.contains("// [test:");
        let text: Vec<&str> = text.lines().filter(|line| !is_tag(line)).collect();
        fs::write(&path, text.join("\n") + "\n").unwrap();
    }
    assert!(files > 5);
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    common::example::commit(&project);

    let commands = guide();
    assert_eq!(commands.len(), 7, "{commands:?}");
    let (last, first) = commands.split_last().unwrap();
    for command in first {
        let command = command.replace("\"Adopt specknit\"", "adopt");
        let args: Vec<&str> = command.split(' ').collect();
        if args[0] == "git" {
            git(&project, &args[1..]);
        } else {
            project.run(&args[1..]).assert_code(0);
        }
    }
    let status = project.run_program("git", &["status", "--porcelain"]);
    assert_eq!(status.stdout(), "");
    assert_eq!(recorded_files(&project).len(), files);

    // Old code does not fail, new code does, until it has its requirement.
    let gate = ["--profile", "ci", "gate"];
    project.write(
        "packages/greeting/src/farewell.ts",
        "export const bye = 1;\n",
    );
    let result = project.run(&gate);
    let report = result.assert_code(1).stdout();
    assert_eq!(report.matches("adoption.untraced").count(), 1, "{result}");
    project.write(
        "specs/001-farewell/spec.md",
        "# Farewell\n\n#### FR-001: Bye\n\n`req:farewell/fr-001#1`\n\nThe page MUST say goodbye.\n\nNeeds: impl, test\n",
    );
    project.write(
        "packages/greeting/src/farewell.ts",
        tag("impl:farewell/fr-001#1") + "export const bye = 1;\n",
    );
    project.write(
        "packages/greeting/src/farewell.test.ts",
        "import { expect, test } from \"vitest\";\n".to_string()
            + &tag("test:farewell/fr-001#1")
            + "test(\"says goodbye\", () => {\n  expect(1).toBe(1);\n});\n",
    );
    Report::new("vitest", "greeting", "packages/greeting")
        .test(&project, "src/farewell.test.ts", "says goodbye", "passed")
        .write(&project);
    project.run(&gate).assert_code(0);

    // An old file gets the requirement, too.
    let old = "packages/greeting/src/index.ts";
    let text = fs::read_to_string(project.path().join(old)).unwrap();
    project.write(old, format!("// See req:farewell/fr-001\n{text}"));
    project.run(&gate).assert_code(1);
    project.write(old, tag("impl:farewell/fr-001#1") + &text);
    let last: Vec<&str> = last.split(' ').collect();
    project.run(&last[1..]).assert_code(0);
    assert_eq!(recorded_files(&project).len(), files - 1);
}
