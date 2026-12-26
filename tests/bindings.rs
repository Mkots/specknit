//! `bindings.toml`: files that belong to a requirement although no tag says so.

mod common;

use common::example::{commit, edit, git, repository};
use common::{Sandbox, field};
use serde_json::{Value, json};

const BINDINGS: &str = "specs/001-greeting/bindings.toml";
/// In packages that nothing depends on and no import leads to.
const TEXTS: &str = "packages/cms/greeting.json";
const FORM: &str = "packages/forms/src/form.ts";
const BOUND: &str = r#"[[bindings]]
requirements = ["FR-002"]
implementation = ["packages/forms/src/**"]
inputs = ["packages/cms/greet*.json"]
"#;

/// The example with two more packages, committed as `main`.
fn project(bindings: &str) -> Sandbox {
    let project = repository();
    project.write("packages/cms/package.json", "{\"name\": \"@example/cms\"}");
    project.write(TEXTS, "{\"nobody\": \"world\"}\n");
    project.write(
        "packages/forms/package.json",
        "{\"name\": \"@example/forms\"}",
    );
    project.write(FORM, "export {};\n");
    if !bindings.is_empty() {
        project.write(BINDINGS, bindings);
    }
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    project
}

#[track_caller]
fn json_of(project: &Sandbox, args: &[&str]) -> Value {
    project.run(&[args, &["--json"]].concat()).json()
}

fn since(command: &str) -> [&str; 3] {
    [command, "--base", "main"]
}

fn bound(relation: &str, file: &str, pattern: &str) -> Value {
    json!({
        "kind": "bound",
        "relation": relation,
        "file": file,
        "pattern": pattern,
        "declared_in": BINDINGS,
    })
}

// [test:bindings/fr-001#1]
#[test]
fn a_feature_binds_files_to_its_requirements() {
    // by the number, by the whole ID, and also to a requirement of another feature
    let text = "[[bindings]]\nrequirements = [\"FR-002\", \"req:escaping/fr-001\"]\ninputs = [\"packages/cms/greet*.json\"]\n";
    let project = project(text);
    let changed = |project: &Sandbox| {
        let report = json_of(project, &["impact", "--file", TEXTS]);
        let ids = field(&report["changed"], "id");
        ids.into_iter().map(str::to_string).collect::<Vec<_>>()
    };
    assert_eq!(
        changed(&project),
        ["req:greeting/fr-002#1", "req:escaping/fr-001#1"]
    );
    // whatever the revision is
    edit(
        &project,
        "specs/001-greeting/spec.md",
        "fr-002#1",
        "fr-002#2",
    );
    assert_eq!(changed(&project)[0], "req:greeting/fr-002#2");

    for (text, line, message) in [
        (
            "\n[[bindings]]\nrequirement = \"FR-001\"\n",
            3,
            "unknown field `requirement`",
        ),
        (
            "[[bindings]]\nrequirements = [\"FR-001\"]\n",
            2,
            "a binding needs `requirements`, and",
        ),
        (
            "[[bindings]]\nrequirements = [\n  \"FR-001#1\",\n]\ninputs = [\"a\"]\n",
            3,
            "`FR-001#1` is no requirement",
        ),
        (
            "[[bindings]]\nrequirements = [\"FR-001\"]\ninputs = [\"../a\"]\n",
            3,
            "invalid pattern `../a`",
        ),
    ] {
        project.write(BINDINGS, text);
        let result = project.run(&["impact", "--file", TEXTS]);
        let expected = format!("{BINDINGS}:{line}: {message}");
        assert!(
            result.assert_code(2).stderr().contains(&expected),
            "{result}"
        );
        let report = json_of(&project, &["lint"]);
        assert_eq!(
            field(&report["findings"], "rule"),
            ["broken-binding"],
            "{report:#}"
        );
        assert_eq!(report["findings"][0]["line"], line);
    }
}

// [test:bindings/fr-002#2]
mod a_changed_file {
    use super::*;

    /// IDs that the gate selects, with the reasons of the first one.
    fn selected(project: &Sandbox) -> (Vec<String>, Value) {
        let report = json_of(project, &since("gate"));
        assert_eq!(report["scope"]["effective"], "affected", "{report:#}");
        let ids = field(&report["requirements"], "id");
        let ids = ids.into_iter().map(str::to_string).collect();
        (ids, report["requirements"][0]["selected_by"].clone())
    }

    #[test]
    fn stays_unknown_if_the_requirement_does_not_exist() {
        let project = project(&BOUND.replace("FR-002", "FR-009"));
        edit(&project, TEXTS, "world", "planet");
        for args in [&["impact", "--file", TEXTS][..], &since("impact")] {
            let report = json_of(&project, args);
            assert_eq!(report["changed"], json!([]), "{report:#}");
            assert_eq!(report["untraced_files"], json!([TEXTS]), "{report:#}");
        }
    }

    #[test]
    fn selects_its_requirement() {
        let project = project("");
        edit(&project, TEXTS, "world", "planet");
        assert_eq!(selected(&project).0, [""; 0]);
        let impact = json_of(&project, &since("impact"));
        assert_eq!(impact["untraced_files"], json!([TEXTS]));

        let project = super::project(BOUND);
        edit(&project, TEXTS, "world", "planet");
        project.write(FORM, "export const form = 1;\n");
        let reasons = json!([
            bound("ownership", FORM, "packages/forms/src/**"),
            bound("dependency", TEXTS, "packages/cms/greet*.json"),
        ]);
        let ids = ["req:greeting/fr-002#1".to_string()];
        assert_eq!(selected(&project), (ids.to_vec(), reasons.clone()));

        let impact = json_of(&project, &since("impact"));
        assert_eq!(field(&impact["changed"], "id"), ids);
        assert_eq!(impact["changed"][0]["reasons"], reasons);
        assert_eq!(impact["changed"][0]["basis"], "possible");
        assert_eq!(impact["untraced_files"], json!([]));
        let brief = json_of(&project, &["context", "--brief", "--base", "main"]);
        assert_eq!(brief["focus"][0]["reasons"], reasons);

        // the tests of the requirement are in these packages
        let plan = json_of(&project, &since("tests"));
        let packages = field(&plan["packages"], "name");
        assert!(packages.contains(&"@example/greeting"), "{packages:?}");
        assert!(packages.contains(&"@example/e2e"), "{packages:?}");
    }

    #[test]
    fn counts_on_both_sides() {
        let project = project(BOUND);
        // neither the file nor the binding is there any more
        std::fs::remove_file(project.path().join(TEXTS)).unwrap();
        std::fs::remove_file(project.path().join(BINDINGS)).unwrap();
        assert_eq!(selected(&project).0, ["req:greeting/fr-002#1"]);
        // which counts for the plan as well
        let plan = json_of(&project, &since("tests"));
        let checks = field(&plan["checks"], "id");
        assert!(
            checks.iter().any(|id| id.contains("greeting/fr-002")),
            "{checks:?}"
        );

        // or both are new
        let project = super::project("");
        project.write(BINDINGS, BOUND);
        edit(&project, TEXTS, "world", "planet");
        assert_eq!(selected(&project).0, ["req:greeting/fr-002#1"]);
    }

    #[test]
    fn is_no_need_if_the_binding_changes() {
        let one =
            "[[bindings]]\nrequirements = [\"FR-002\"]\ninputs = [\"packages/cms/greet*.json\"]\n";
        let binding = |change: &str, relation: &str, pattern: &str| {
            json!({
                "kind": "binding",
                "change": change,
                "relation": relation,
                "pattern": pattern,
                "declared_in": BINDINGS,
            })
        };
        let old = "packages/cms/greet*.json";
        let gone = binding("removed", "dependency", old);
        let other = "packages/cms/other.json";
        for (text, reasons) in [
            (String::new(), json!([gone])),
            (
                one.replace(old, other),
                json!([binding("added", "dependency", other), gone]),
            ),
            (
                one.replace("inputs", "implementation"),
                json!([binding("added", "ownership", old), gone]),
            ),
            (one.replace("FR-002", "FR-001"), json!([gone])),
        ] {
            let project = project(one);
            project.write(BINDINGS, &text);
            let (ids, _) = selected(&project);
            assert!(
                ids.contains(&"req:greeting/fr-002#1".to_string()),
                "{ids:?}"
            );
            let first = "req:greeting/fr-001#1".to_string();
            assert_eq!(ids.contains(&first), text.contains("FR-001"), "{ids:?}");
            let gate = json_of(&project, &since("gate"));
            let impact = json_of(&project, &since("impact"));
            for list in [&gate["requirements"], &impact["changed"]] {
                let list = list.as_array().unwrap();
                let own = list.iter().find(|r| r["id"] == "req:greeting/fr-002#1");
                let own = own.unwrap();
                let found = own.get("selected_by").unwrap_or(&own["reasons"]);
                assert_eq!(*found, reasons, "{text}");
            }
            let text = project.run(&since("gate"));
            assert!(text.stdout().contains(BINDINGS), "{text}");
        }

        // a comment, another order and two tables instead of one
        let project = project(BOUND);
        let same = "# The texts\n[[bindings]]\nrequirements = [\"req:greeting/fr-002\"]\ninputs = [\"packages/cms/greet*.json\"]\n\n\
                    [[bindings]]\nimplementation = [\"packages/forms/src/**\"]\nrequirements = [\"FR-002\"]\n";
        project.write(BINDINGS, same);
        assert_eq!(selected(&project).0, [""; 0]);
        assert_eq!(json_of(&project, &since("impact"))["changed"], json!([]));
        // one that cannot be understood
        project.write(BINDINGS, "[[bindings]]\n");
        let report = json_of(&project, &since("gate"));
        assert_eq!(report["scope"]["effective"], "full");
    }

    #[test]
    fn affects_everything_if_the_bindings_of_the_base_are_broken() {
        let project = project("[[bindings]]\n");
        project.write(BINDINGS, BOUND);
        edit(&project, TEXTS, "world", "planet");
        let report = json_of(&project, &since("gate"));
        let reason = report["scope"]["fallback"][0].as_str().unwrap();
        assert!(
            reason.starts_with("the bindings of the base are unknown: "),
            "{reason}"
        );
        // the others go on with those of today
        project.run(&since("review")).assert_code(0);
        let impact = json_of(&project, &since("impact"));
        assert_eq!(field(&impact["changed"], "id"), ["req:greeting/fr-002#1"]);
    }

    #[test]
    fn is_shown_with_a_changed_requirement() {
        let project = project(BOUND);
        edit(&project, TEXTS, "world", "planet");
        let review = json_of(&project, &since("review"));
        assert_eq!(review["changes"], json!([]));
        edit(
            &project,
            "specs/001-greeting/spec.md",
            "greet the world",
            "greet everybody",
        );
        let review = json_of(&project, &since("review"));
        let files = &review["changes"][0]["bound_files"];
        assert_eq!(field(files, "file"), [TEXTS]);
        assert_eq!(field(files, "relation"), ["dependency"]);
        let text = project.run(&since("review"));
        let line = format!(
            "    ? {TEXTS} is bound as input (`packages/cms/greet*.json` in {BINDINGS}), and changed\n"
        );
        assert!(text.stdout().contains(&line), "{text}");
    }
}

// [test:bindings/fr-003#1]
#[test]
fn a_binding_is_no_evidence() {
    let project = project("");
    let spec = "\n### FR-003: Greet twice\n\n`req:greeting/fr-003#1`\n\nIt MUST greet twice.\n\nNeeds: impl, test\n";
    let text = project.read("specs/001-greeting/spec.md");
    project.write("specs/001-greeting/spec.md", text + spec);
    let binding = "[[bindings]]\nrequirements = [\"FR-003\"]\nimplementation = [\"packages/forms/**\"]\ninputs = [\"packages/cms/**\"]\n";
    let state = |project: &Sandbox| {
        let mut states = Vec::new();
        for args in [
            &["trace"][..],
            &["verify"],
            &["gate"],
            &["matrix"],
            &["query", "greeting/fr-003"],
        ] {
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
    assert_eq!(before[0].0, 1);
    project.write(BINDINGS, binding);
    assert_eq!(state(&project), before);
}

// [test:bindings/fr-004#1]
#[test]
fn a_binding_that_leads_nowhere_is_found() {
    let project = project(BOUND);
    let lint = |project: &Sandbox| json_of(project, &["lint"])["findings"].clone();
    assert_eq!(lint(&project), json!([]));
    std::fs::remove_file(project.path().join(TEXTS)).unwrap();
    project.write(BINDINGS, BOUND.replace("FR-002", "FR-009"));
    let finding = |rule: &str, severity: &str, line: usize, message: &str| json!({"rule": rule, "severity": severity, "file": BINDINGS, "line": line, "message": message});
    let expected = json!([
        finding(
            "broken-binding",
            "error",
            2,
            "there is no requirement `FR-009`"
        ),
        finding(
            "dead-pattern",
            "warning",
            4,
            "the pattern `packages/cms/greet*.json` fits no file"
        ),
    ]);
    assert_eq!(lint(&project), expected);
    project.run(&["lint"]).assert_code(1);

    // a file that Git ignores does not count
    project.write(BINDINGS, BOUND);
    project.write(TEXTS, "{}\n");
    project.write("packages/cms/.gitignore", "*.json\n");
    assert_eq!(field(&lint(&project), "rule"), ["dead-pattern"]);
    project.run(&["lint"]).assert_code(0);
    project.run(&["--profile", "ci", "lint"]).assert_code(1);
}

// [test:bindings/fr-005#2]
#[test]
fn every_output_says_what_kind_of_relation_it_shows() {
    let project = project(BOUND);
    let brief = ["context", "--brief", "--requirement", "greeting/fr-002"];
    let entry = |relation: &str, pattern: &str| {
        json!({
            "id": "req:greeting/fr-002#1",
            "relation": relation,
            "patterns": [pattern],
            "declared_in": BINDINGS,
        })
    };
    let report = json_of(&project, &brief);
    let expected = json!([
        entry("ownership", "packages/forms/src/**"),
        entry("dependency", "packages/cms/greet*.json"),
    ]);
    assert_eq!(report["bindings"], expected);
    let files = field(&report["code"], "file");
    assert!(!files.contains(&FORM), "{files:?}");
    let text = project.run(&brief);
    assert!(
        text.stdout()
            .contains("## Bound files, which are a claim and no evidence\n"),
        "{text}"
    );
    let line = "- For `req:greeting/fr-002#1`, ownership: `packages/forms/src/**` ";
    assert!(text.stdout().contains(line), "{text}");

    edit(&project, TEXTS, "world", "planet");
    project.write(FORM, "export const form = 1;\n");
    for (command, start) in [("gate", "  req:greeting/fr-002#1  "), ("impact", "    • ")] {
        let text = project.run(&since(command));
        let changed = if command == "gate" {
            " changed, which"
        } else {
            ""
        };
        let line = format!(
            "{start}{FORM}{changed} is bound as implementation (`packages/forms/src/**` in {BINDINGS})\n"
        );
        assert!(text.stdout().contains(&line), "{text}");
    }
}
