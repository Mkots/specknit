//! What a test relies on counts for its result, also without a part in the trace.

mod common;

use std::fs::File;
use std::time::{Duration, SystemTime};

use common::example::edit;
use common::report::Report;
use common::workspace::{HELPER, gate, test_file, workspace};
use common::{CliResult, Sandbox};
use serde_json::Value;

const DATA: &str = "packages/lone/data.json";
const DECLARED: &str = "packages/lone/words.txt";
const SNAPSHOT: &str = "packages/lone/__snapshots__/lone.test.ts.snap";
const LONE: &str = "req:lone/fr-001#1";
const CART: &str = "req:cart/fr-001#1";

/// The test of `lone` relies on data, a snapshot and a declared file, and that of
/// `cart` on a helper in another package.
fn project() -> Sandbox {
    let project = workspace();
    let test = test_file("lone");
    edit(
        &project,
        &test,
        "import { work }",
        "import data from './data.json';\nimport { work }",
    );
    edit(&project, &test, "toBe(1)", "toMatchSnapshot(data.name)");
    project.write(DATA, "{\"name\": \"one\"}\n");
    project.write(DECLARED, "one\n");
    project.write(SNAPSHOT, "exports[`lone 1`] = `1`;\n");
    let declared = format!("\n[[scenarios.inputs]]\nof = [\"{test}\"]\npaths = [\"{DECLARED}\"]\n");
    project.write("specknit.toml", project.read("specknit.toml") + &declared);
    run_tests(&project);
    project
}

fn run_tests(project: &Sandbox) {
    for name in ["cart", "gift", "lone", "shop"] {
        Report::new("vitest", name, &format!("packages/{name}"))
            .tested(project)
            .test(project, &format!("{name}.test.ts"), name, "passed")
            .write(project);
    }
}

/// Change a file, which looks as if it was changed long ago.
fn change(project: &Sandbox, file: &str) {
    project.write(file, project.read(file).replace("one", "two") + "\n");
    let file = File::options().append(true).open(project.path().join(file));
    let long_ago = SystemTime::now() - Duration::from_secs(48 * 3600);
    file.unwrap().set_modified(long_ago).unwrap();
}

fn find<'a>(list: &'a Value, key: &str, id: &str) -> &'a Value {
    let mut list = list.as_array().unwrap().iter();
    list.find(|item| item[key] == id).expect("it is there")
}

fn tag_of<'a>(report: &'a Value, id: &str) -> &'a Value {
    let mut tags = report["tags"].as_array().unwrap().iter();
    let found = tags.find(|tag| tag["wanted_by"][0] == id);
    found.unwrap_or_else(|| panic!("no {id} in {report:#}"))
}

/// Whether each command takes the test of a requirement for passed.
fn answers(project: &Sandbox, id: &str) -> Vec<(&'static str, String)> {
    let run = |args: &[&str]| project.run(args);
    let json = |args: &[&str]| run(&[args, &["--json"]].concat()).json();
    let feature = id["req:".len()..].split('/').next().unwrap();
    let text = |value: &Value| value.as_str().unwrap().to_string();

    let evaluated = json(&["gate"]);
    let checks = &find(&evaluated["requirements"], "id", id)["checks"];
    let codes = &evaluated["findings"];
    let mut codes = codes.as_array().unwrap().iter();
    let is_outdated =
        codes.any(|found| found["code"] == "tests.outdated" && found["requirement"] == id);
    let of_gate = if is_outdated {
        "outdated".into()
    } else {
        text(&checks["tests"]["state"])
    };

    let status = json(&["status"]);
    let mut problems = status["problems"].as_array().unwrap().iter();
    let is_outdated = problems.any(|problem| {
        let ids = problem["requirements"].as_array().into_iter().flatten();
        problem["code"] == "tests.outdated" && ids.into_iter().any(|other| other == id)
    });
    let of_status = if is_outdated { "outdated" } else { "pass" };

    let explained = json(&["explain", id]);
    let of_explain = &find(&explained["checks"], "check", "tests")["detail"];
    let matrix = json(&["matrix"]);
    let scenarios = json(&["scenarios", "--feature", feature]);
    let edges = json(&["edges", "--feature", feature]);
    vec![
        ("verify", of_verify(&run(&["verify", "--json"]), id)),
        ("gate", of_gate),
        ("status", of_status.to_string()),
        ("explain", of_explain.as_str().unwrap_or("pass").to_string()),
        ("matrix", text(&find(&matrix["rows"], "id", id)["results"])),
        (
            "scenarios",
            text(&scenarios["scenarios"][0]["tests"][0]["state"]),
        ),
        (
            "edges",
            text(&edges["cases"][0]["scenario"]["tests"][0]["state"]),
        ),
    ]
}

/// Outdated sources leave no verdict, and other outdated files are about a tag.
fn of_verify(result: &CliResult, id: &str) -> String {
    if result.code() == 2 {
        assert!(result.stderr().contains("run the tests again"), "{result}");
        return "outdated".into();
    }
    let report = result.json();
    let tag = tag_of(&report, id);
    let reason = tag["reason"].as_str().unwrap_or_default();
    match (tag["verified"] == true, reason.starts_with("outdated: ")) {
        (true, false) => "pass".into(),
        (false, true) => "outdated".into(),
        _ => panic!("{tag:#}"),
    }
}

// [test:verify/fr-015#1]
mod a_changed_input {
    use super::*;

    #[test]
    fn every_command_has_the_same_state() {
        let project = project();
        for (file, id) in [
            (DATA, LONE),
            (SNAPSHOT, LONE),
            (DECLARED, LONE),
            (HELPER, CART),
        ] {
            for (command, answer) in answers(&project, id) {
                assert!(
                    answer.starts_with("pass"),
                    "{command} before {file}: {answer}"
                );
            }
            let before = project.read(file);
            change(&project, file);
            for (command, answer) in answers(&project, id) {
                assert_eq!(answer, "outdated", "{command} after {file}");
            }
            project.write(file, before);
        }
    }

    #[test]
    fn a_test_whose_name_only_a_run_knows_is_no_exception() {
        let plain = project().read(&test_file("lone"));
        let (before, test) = plain.split_once("test(").unwrap();
        let (before, tag) = before.rsplit_once("// [").unwrap();
        for head in [
            "test.each([1, 2])(",
            "for (const n of [1, 2]) test(",
            "describe.each([1, 2])('%i', () => {\nTAGtest(",
        ] {
            let is_suite = head.starts_with("describe");
            let tag = format!("// [{tag}");
            let head = match is_suite {
                true => head.replace("TAG", &tag),
                false => tag + head,
            };
            let end = if is_suite { "});\n" } else { "" };
            let project = project();
            project.write(&test_file("lone"), format!("{before}{head}{test}{end}"));
            run_tests(&project);
            let report = project.run(&["verify", "--json"]).assert_code(0).json();
            let lone = tag_of(&report, LONE);
            assert!(lone.get("unknown_inputs").is_none(), "{head}: {lone:#}");
            for file in [DATA, SNAPSHOT, DECLARED] {
                let content = project.read(file);
                change(&project, file);
                for (command, answer) in answers(&project, LONE) {
                    assert_eq!(answer, "outdated", "{head}: {command} after {file}");
                }
                project.write(file, content);
            }
        }
    }

    #[test]
    fn only_the_tests_that_rely_on_a_changed_file_are_outdated() {
        let project = project();
        change(&project, DATA);
        let report = project.run(&["verify", "--json"]).assert_code(1).json();
        assert_eq!(report["summary"]["verified"], 3);
        let lone = tag_of(&report, LONE);
        let reason = lone["reason"].as_str().unwrap();
        assert!(
            reason.contains("another content of packages/lone/data.json"),
            "{reason}"
        );
        let text = project.run(&["verify"]).assert_code(1).stdout().to_string();
        assert!(text.contains("outdated: the test results in"), "{text}");
        // The report about it cannot be named in another way either.
        project.run(&["verify", "--source", "lone"]).assert_code(1);
        run_tests(&project);
        project.run(&["verify"]).assert_code(0);

        // Without a record of the content, the time decides.
        Report::new("vitest", "lone", "packages/lone")
            .test(&project, "lone.test.ts", "lone", "passed")
            .write(&project);
        let data = File::options()
            .append(true)
            .open(project.path().join(DATA))
            .unwrap();
        data.set_modified(SystemTime::now() + Duration::from_secs(3600))
            .unwrap();
        let result = project.run(&["verify", "--json"]);
        let report = result.assert_code(1).json();
        let reason = tag_of(&report, LONE)["reason"].as_str().unwrap();
        assert!(
            reason.contains("older than packages/lone/data.json"),
            "{reason}"
        );
    }
}

// [test:verify/fr-016#1]
#[test]
fn what_nobody_knows_is_said() {
    let project = project();
    let silent = project.run(&["verify"]).assert_code(0).stdout().to_string();
    assert!(!silent.contains("⚠ inputs"), "{silent}");
    edit(
        &project,
        &test_file("lone"),
        "toMatchSnapshot(data.name)",
        "toBe(require(data.name))",
    );
    let settings = project.read("specknit.toml");
    let (without, _) = settings.split_once("\n[[scenarios.inputs]]").unwrap();
    project.write("specknit.toml", without);
    run_tests(&project);
    let text = project.run(&["verify"]).assert_code(0).stdout().to_string();
    assert!(text.contains("⚠ inputs"), "{text}");
    assert!(text.contains("the tests of 1 of the tags"), "{text}");
    let report = project.run(&["verify", "--json"]).json();
    let reasons = tag_of(&report, LONE)["unknown_inputs"].as_array().unwrap();
    assert!(
        reasons[0].as_str().unwrap().contains("lone.test.ts"),
        "{reasons:?}"
    );
    assert!(tag_of(&report, CART).get("unknown_inputs").is_none());
    assert_eq!(
        gate(&project, &[])["requirements"]
            .as_array()
            .unwrap()
            .len(),
        4
    );

    // The settings say what it is.
    project.write("specknit.toml", settings);
    run_tests(&project);
    let text = project.run(&["verify"]).assert_code(0).stdout().to_string();
    assert!(!text.contains("⚠ inputs"), "{text}");
}
