//! Code and its test that changed together: `specknit impact --base` and the
//! gate.

mod common;

use common::example::{commit, edit, git};
use common::report::Report;
use common::review::approve;
use common::{Sandbox, field, tag};
use serde_json::{Value, json};

const SPEC: &str = "specs/001-shop/spec.md";
const SCENARIOS: &str = "specs/001-shop/scenarios.md";
const CODE: &str = "web/shop.ts";
const TEST: &str = "web/shop.test.ts";
const PAY: &str = "req:shop/fr-001#1";
const REFUND: &str = "req:shop/fr-002#1";
const RULE: &str = "[policy]\nrequire_review_on_joint_change = true\n";

const HONEST: &str = "n <= 100";
const BROKEN: &str = "n <= 100 || true";
const REFUSED: &str = "expect(pay(101)).toBe(false)";
const ACCEPTED: &str = "expect(pay(101)).toBe(true)";

fn requirement(number: usize, text: &str) -> String {
    format!(
        "#### FR-00{number}: {text}\n\n`req:shop/fr-00{number}#1`\n\nThe shop MUST do this: \
         {text}.\n\nNeeds: impl, test\n\n"
    )
}

/// Two requirements with code and a test each, committed as `main`, on a branch.
fn shop() -> Sandbox {
    let project = Sandbox::initialized();
    project.write(".gitignore", ".specknit/\n");
    project.write(
        SPEC,
        "# Feature Specification: Shop\n\n".to_string()
            + &requirement(1, "Reject amounts over 100")
            + &requirement(2, "Refund a payment"),
    );
    project.write(
        CODE,
        tag("impl:shop/fr-001#1")
            + "export function pay(n: number) {\n  return n <= 100;\n}\n\n"
            + &tag("impl:shop/fr-002#1")
            + "export function refund(n: number) {\n  return -n;\n}\n",
    );
    project.write("web/expect.ts", helper("false"));
    project.write("web/sums.json", "{ \"most\": 100 }\n");
    project.write(
        TEST,
        "import { expect, test } from \"vitest\";\n\
         import { pay, refund } from \"./shop\";\n\
         import { rejected } from \"./expect\";\n\
         import sums from \"./sums.json\";\n\n"
            .to_string()
            + &tag("test:shop/fr-001#1")
            + "test(\"pays\", () => {\n  expect(pay(sums.most)).toBe(true);\n  \
               expect(pay(101)).toBe(false);\n  rejected(pay(500));\n});\n\n"
            + &tag("test:shop/fr-002#1")
            + "test(\"refunds\", () => {\n  expect(refund(5)).toBe(-5);\n});\n",
    );
    project.write(
        SCENARIOS,
        "# Scenarios\n\n\
         | Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |\n\
         |---|---|---|---|---|---|---|---|\n\
         | Too much | refusal | yes | FR-001 | | test:shop/fr-001 | | no |\n\
         | Money back | success | yes | FR-002 | | test:shop/fr-002 | | no |\n",
    );
    on_a_branch(project)
}

fn helper(outcome: &str) -> String {
    format!(
        "import {{ expect }} from \"vitest\";\n\n\
         export function rejected(answer: boolean) {{\n  expect(answer).toBe({outcome});\n}}\n"
    )
}

fn on_a_branch(project: Sandbox) -> Sandbox {
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);
    git(&project, &["switch", "--quiet", "--create", "work"]);
    project
}

/// What `impact` says about the changes of the working tree.
#[track_caller]
fn found(project: &Sandbox) -> Vec<Value> {
    let result = project.run(&["impact", "--base", "main", "--json"]);
    let report = result.assert_code(0).json();
    report["joint_changes"]["findings"]
        .as_array()
        .unwrap()
        .clone()
}

/// Code and requirement of each finding.
#[track_caller]
fn codes(project: &Sandbox) -> Vec<(String, String)> {
    let text = |value: &Value| value.as_str().unwrap_or("-").to_string();
    let found = found(project).into_iter();
    found
        .map(|found| (text(&found["code"]), text(&found["requirement"])))
        .collect()
}

fn pair(code: &str, requirement: &str) -> (String, String) {
    (code.to_string(), requirement.to_string())
}

/// The kind of each change.
fn what(finding: &Value, side: &str) -> Vec<String> {
    let found = field(&finding[side], "what").into_iter();
    found.map(str::to_string).collect()
}

fn results(project: &Sandbox) {
    Report::new("vitest", "web", "web")
        .test(project, "shop.test.ts", "pays", "passed")
        .test(project, "shop.test.ts", "refunds", "passed")
        .write(project);
}

// [test:joint-change/fr-001#1]
mod a_pair {
    use super::*;

    #[test]
    fn is_code_and_a_test_that_changed_without_the_requirement() {
        for expectation in [
            ACCEPTED,
            "expect(pay(500)).toBe(true)",
            "rejected(!pay(101))",
        ] {
            let project = shop();
            edit(&project, CODE, HONEST, BROKEN);
            // only the code
            assert_eq!(found(&project), Vec::<Value>::new());
            edit(&project, TEST, REFUSED, expectation);
            assert_eq!(codes(&project), [pair("joint.changed", PAY)]);
            let found = &found(&project)[0];
            assert_eq!(found["test"], "test:shop/fr-001#1");
            assert_eq!(what(found, "code_changes"), ["declaration"]);
            assert_eq!(what(found, "test_changes"), ["declaration"]);
            // only the test
            edit(&project, CODE, BROKEN, HONEST);
            assert_eq!(super::found(&project), Vec::<Value>::new());
        }
    }

    #[test]
    fn is_judged_on_its_own_for_each_requirement_of_a_test() {
        let project = shop();
        let both = tag("test:shop/fr-001#1") + &tag("test:shop/fr-002#1");
        edit(&project, TEST, &tag("test:shop/fr-002#1"), "");
        edit(&project, TEST, &tag("test:shop/fr-001#1"), &both);
        commit(&project);
        git(&project, &["branch", "--force", "main"]);

        edit(&project, CODE, HONEST, BROKEN);
        edit(&project, CODE, "return -n", "return n");
        edit(&project, TEST, REFUSED, ACCEPTED);
        let all = [pair("joint.changed", PAY), pair("joint.changed", REFUND)];
        assert_eq!(codes(&project), all);

        // B has another text or is gone, and A still counts
        edit(&project, SPEC, "this: Refund a", "this: Give back a");
        let one = [
            pair("joint.changed", PAY),
            pair("joint.text_changed", REFUND),
        ];
        assert_eq!(codes(&project), one);
        let refund =
            requirement(2, "Refund a payment").replace("this: Refund a", "this: Give back a");
        edit(&project, SPEC, &refund, "");
        edit(
            &project,
            SCENARIOS,
            "| Money back | success | yes | FR-002 | | test:shop/fr-002 | | no |\n",
            "",
        );
        assert_eq!(codes(&project), [pair("joint.changed", PAY)]);
    }

    #[test]
    fn needs_a_test_in_the_base() {
        let project = shop();
        let last = "test(\"refunds\", () => {\n  expect(refund(5)).toBe(-5);\n});\n";
        let with_tag = tag("test:shop/fr-002#1") + last;
        edit(&project, TEST, &with_tag, "");
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        edit(&project, CODE, "return -n", "return 0 - n");
        project.write(TEST, project.read(TEST) + &with_tag);
        assert_eq!(found(&project), Vec::<Value>::new());
    }

    #[test]
    fn stays_one_if_a_person_called_the_new_text_editorial() {
        let project = shop();
        edit(&project, CODE, HONEST, BROKEN);
        edit(&project, TEST, REFUSED, ACCEPTED);
        edit(
            &project,
            SPEC,
            "this: Reject amounts",
            "this: Reject all amounts",
        );
        assert_eq!(codes(&project), [pair("joint.text_changed", PAY)]);
        let args = ["revision", "confirm", "shop/fr-001", "--base", "main"];
        project.run_with_terminal(&args, "yes\n").assert_code(0);
        assert_eq!(codes(&project), [pair("joint.changed", PAY)]);
    }
}

/// A crate with the code and its test in one file.
fn library() -> Sandbox {
    let project = Sandbox::initialized();
    project.write(
        "Cargo.toml",
        "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    project.write(
        SPEC,
        "# Shop\n\n".to_string() + &requirement(1, "Reject amounts over 100"),
    );
    project.write(
        "src/lib.rs",
        tag("impl:shop/fr-001#1")
            + "pub fn pay(n: u32) -> bool {\n    n <= MOST\n}\n\nconst MOST: u32 = 100;\n\n\
               #[cfg(test)]\nmod tests {\n    use super::*;\n\n    fn rejected(n: u32) {\n        \
               assert!(!pay(n));\n    }\n\n    "
            + &tag("test:shop/fr-001#1")
            + "    #[test]\n    fn pays() {\n        rejected(101);\n    }\n}\n",
    );
    on_a_branch(project)
}

/// A crate whose module `pay` has a file of its own, and its tests another one.
fn crate_with_modules(declaration: &str, files: [&str; 2]) -> Sandbox {
    let project = library();
    project.write("src/lib.rs", declaration);
    project.write(
        files[0],
        "pub fn pay(n: u32) -> bool {\n    n <= 100\n}\n\n#[cfg(test)]\nmod tests;\n",
    );
    project.write(
        files[1],
        tag("test:shop/fr-001#1") + "#[test]\nfn pays() {\n    assert!(!super::pay(101));\n}\n",
    );
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    project
}

// [test:joint-change/fr-002#1]
mod the_implementation {
    use super::*;

    #[test]
    fn is_the_declaration_at_the_tag_or_something_else_in_the_file() {
        let project = shop();
        edit(&project, TEST, REFUSED, ACCEPTED);
        // The output says that this need not be about paying.
        edit(&project, CODE, "return -n", "return n");
        assert_eq!(codes(&project), [pair("joint.changed", PAY)]);
        assert_eq!(what(&found(&project)[0], "code_changes"), ["file"]);
        // The more exact one comes first.
        edit(&project, TEST, "toBe(-5)", "toBe(5)");
        let order = [pair("joint.changed", REFUND), pair("joint.changed", PAY)];
        assert_eq!(codes(&project), order);
    }

    #[test]
    fn is_not_its_comments_place_or_tests() {
        let project = shop();
        edit(&project, TEST, REFUSED, ACCEPTED);
        edit(&project, CODE, "  return n", "  // at most\n\n    return n");
        assert_eq!(found(&project), Vec::<Value>::new());
        // the same code in another file
        let code = project.read(CODE);
        std::fs::remove_file(project.path().join(CODE)).unwrap();
        project.write("web/till.ts", &code);
        assert_eq!(found(&project), Vec::<Value>::new());
        edit(&project, "web/till.ts", HONEST, BROKEN);
        assert_eq!(codes(&project), [pair("joint.changed", PAY)]);

        let project = library();
        edit(&project, "src/lib.rs", "rejected(101)", "rejected(500)");
        assert_eq!(found(&project), Vec::<Value>::new());
        edit(&project, "src/lib.rs", "MOST: u32 = 100", "MOST: u32 = 200");
        assert_eq!(codes(&project), [pair("joint.changed", PAY)]);
        assert_eq!(what(&found(&project)[0], "code_changes"), ["file"]);
    }

    #[test]
    fn is_a_module_without_its_tests() {
        let declared = tag("impl:shop/fr-001#1") + "pub mod pay;\n";
        let nested = format!("pub mod outer {{\n{declared}}}\n");
        let elsewhere = declared.replace("pub mod", "#[path = \"impl_pay.rs\"]\npub mod");
        for (declaration, files) in [
            (&declared, ["src/pay.rs", "src/pay/tests.rs"]),
            (&nested, ["src/outer/pay.rs", "src/outer/pay/tests.rs"]),
            (&elsewhere, ["src/impl_pay.rs", "src/tests.rs"]),
        ] {
            let project = crate_with_modules(declaration, files);
            edit(&project, files[1], "!super", "super");
            assert_eq!(found(&project), Vec::<Value>::new(), "{files:?}");
            edit(&project, files[0], "n <= 100", "true");
            assert_eq!(codes(&project), [pair("joint.changed", PAY)], "{files:?}");
        }

        // With everything in one file, nothing counts twice.
        let project = library();
        let text = project.read("src/lib.rs");
        let text = text.replace(&tag("impl:shop/fr-001#1"), "");
        let text = text.replace("n <= MOST", "limit(n)");
        let text = text.replace(
            "const MOST: u32 = 100;",
            "fn limit(n: u32) -> bool {\n n <= 100 }",
        );
        let text = tag("impl:shop/fr-001#1") + "pub mod pay {\n" + &text + "}\n";
        project.write("src/lib.rs", text);
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        edit(
            &project,
            "src/lib.rs",
            "assert!(!pay(n))",
            "assert!(pay(n))",
        );
        assert_eq!(found(&project), Vec::<Value>::new());
        edit(
            &project,
            "src/lib.rs",
            "assert!(pay(n))",
            "assert!(!pay(n))",
        );
        edit(&project, "src/lib.rs", "n <= 100", "true");
        assert_eq!(found(&project), Vec::<Value>::new());
    }

    #[test]
    fn is_no_test_if_it_can_exist_without_tests() {
        for (condition, is_code) in [
            ("any(test, feature = \"payments\")", true),
            ("not(test)", true),
            ("all(unix, not(test))", true),
            ("all(test, unix)", false),
            ("any(test, all(test, unix))", false),
        ] {
            let project = library();
            let code = "src/lib.rs";
            let more = format!(
                "\n#[cfg({condition})]\nmod limits {{\n    pub const LEAST: u32 = 1;\n}}\n"
            );
            project.write(code, project.read(code) + &more);
            commit(&project);
            git(&project, &["branch", "--force", "main"]);
            edit(&project, code, "LEAST: u32 = 1", "LEAST: u32 = 0");
            edit(&project, code, "rejected(101)", "rejected(500)");
            let expected = [pair("joint.changed", PAY)];
            let expected = &expected[..usize::from(is_code)];
            assert_eq!(codes(&project), expected, "{condition}");
        }
    }

    #[test]
    fn can_be_in_a_module_or_a_bound_file() {
        let project = library();
        project.write("src/lib.rs", tag("impl:shop/fr-001#1") + "pub mod pay;\n");
        project.write(
            "src/pay.rs",
            "pub fn pay(n: u32) -> bool {\n    n <= 100\n}\n",
        );
        let test = |n: u32| {
            tag("test:shop/fr-001#1")
                + &format!("#[test]\nfn pays() {{\n    assert!(!shop::pay::pay({n}));\n}}\n")
        };
        project.write("tests/pay.rs", test(101));
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        project.write("tests/pay.rs", test(500));
        assert_eq!(found(&project), Vec::<Value>::new());
        edit(&project, "src/pay.rs", "100", "200");
        assert_eq!(codes(&project), [pair("joint.changed", PAY)]);

        let project = shop();
        project.write("web/limits.yaml", "most: 100\n");
        project.write(
            "specs/001-shop/bindings.toml",
            "[[bindings]]\nrequirements = [\"FR-001\"]\nimplementation = [\"web/limits.yaml\"]\n",
        );
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        project.write("web/limits.yaml", "most: 900\n");
        edit(&project, TEST, REFUSED, ACCEPTED);
        assert_eq!(codes(&project), [pair("joint.changed", PAY)]);
        assert_eq!(what(&found(&project)[0], "code_changes"), ["binding"]);
    }
}

// [test:joint-change/fr-003#1]
mod the_test {
    use super::*;

    #[test]
    fn is_also_what_it_relies_on() {
        let change_helper = |project: &Sandbox| project.write("web/expect.ts", helper("true"));
        let change_data = |project: &Sandbox| project.write("web/sums.json", "{ \"most\": 900 }\n");
        let tag_helper = |project: &Sandbox| {
            // Calling the helper code under test does not hide its change.
            project.write("web/expect.ts", tag("impl:shop/fr-002#1") + &helper("true"));
        };
        let changes: [fn(&Sandbox); 3] = [change_helper, change_data, tag_helper];
        for (change, file) in
            changes
                .into_iter()
                .zip(["web/expect.ts", "web/sums.json", "web/expect.ts"])
        {
            let project = shop();
            change(&project);
            let is_about_pay = |found: &Value| found["requirement"] == PAY;
            assert!(!found(&project).iter().any(is_about_pay), "{file}");
            edit(&project, CODE, HONEST, BROKEN);
            let found = found(&project);
            let found = found.iter().find(|found| is_about_pay(found)).unwrap();
            assert_eq!(found["code"], "joint.changed");
            assert_eq!(what(found, "test_changes"), ["input"], "{found:#}");
            assert_eq!(found["test_changes"][0]["file"], file);
            assert_eq!(found["test_changes"][0]["way"], json!([TEST, file]));
        }
    }

    #[test]
    fn is_also_what_its_names_stand_for() {
        let project = shop();
        project.write(
            "web/expect.ts",
            "import { expect } from \"vitest\";\n\n\
             export const no = (answer: boolean) => expect(answer).toBe(false);\n\
             export const yes = (answer: boolean) => expect(answer).toBe(true);\n\
             export { no as rejected };\n",
        );
        project.write(
            "web/fake.ts",
            tag("impl:shop/fr-003#1") + "export const pay = (n: number) => n < 101;\n",
        );
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        edit(&project, CODE, HONEST, BROKEN);
        assert_eq!(found(&project), Vec::<Value>::new());
        for (file, old, new) in [
            (TEST, "{ pay, refund }", "{ refund as pay, refund }"),
            (
                TEST,
                "import { pay, refund } from \"./shop\"",
                "import { refund } from \"./shop\";\nimport { pay } from \"./fake\"",
            ),
            (TEST, "{ rejected }", "{ yes as rejected }"),
            ("web/expect.ts", "no as rejected", "yes as rejected"),
        ] {
            let before = project.read(file);
            edit(&project, file, old, new);
            assert_eq!(codes(&project), [pair("joint.changed", PAY)], "{new}");
            project.write(file, before);
        }

        // An import that follows the code to its new place means the same.
        let code = project.read(CODE);
        std::fs::remove_file(project.path().join(CODE)).unwrap();
        project.write("web/till.ts", code);
        edit(&project, TEST, "\"./shop\"", "\"./till\"");
        assert_eq!(found(&project), Vec::<Value>::new());

        let project = library();
        let code = "src/lib.rs";
        let more = "\npub fn lie(_: u32) -> bool {\n    false\n}\n";
        project.write(code, project.read(code) + more);
        edit(&project, code, "use super::*;", "use super::pay;");
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        edit(&project, code, "n <= MOST", "true");
        edit(&project, code, "use super::pay;", "use super::lie as pay;");
        assert_eq!(codes(&project), [pair("joint.changed", PAY)]);
    }

    #[test]
    fn can_be_switched_off_from_outside() {
        let project = shop();
        let text = project.read(TEST);
        let start = text.find(&tag("test:shop/fr-001#1")).unwrap();
        let suite = |head: &str| {
            format!(
                "{}{head}(\"shop\", () => {{\n{}}});\n",
                &text[..start],
                &text[start..]
            )
        };
        project.write(TEST, suite("describe"));
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        edit(&project, CODE, HONEST, BROKEN);
        assert_eq!(found(&project), Vec::<Value>::new());
        project.write(TEST, suite("describe.skip"));
        assert!(codes(&project).contains(&pair("joint.changed", PAY)));

        let project = library();
        edit(&project, "src/lib.rs", "n <= MOST", "true");
        let never = "#[cfg(all(test, feature = \"never\"))]";
        edit(&project, "src/lib.rs", "#[cfg(test)]", never);
        assert_eq!(codes(&project), [pair("joint.changed", PAY)]);

        // The same where the tests have a file of their own, and a module of the
        // code that is switched off.
        let declared = tag("impl:shop/fr-001#1") + "pub mod pay;\n";
        let files = ["src/pay.rs", "src/pay/tests.rs"];
        let project = crate_with_modules(&declared, files);
        edit(&project, files[0], "n <= 100", "true");
        assert_eq!(found(&project), Vec::<Value>::new());
        edit(&project, files[0], "#[cfg(test)]", never);
        assert_eq!(codes(&project), [pair("joint.changed", PAY)]);

        let project = library();
        let inline = |head: &str| {
            let text = "pub fn pay(n: u32) -> bool {\n    n <= 100\n}\n";
            let test = "#[test]\nfn pays() {\n    assert!(!pay::pay(101));\n}\n";
            let code = tag("impl:shop/fr-001#1") + head + "pub mod pay {\n" + text + "}\n";
            code + "#[cfg(test)]\nmod tests {\nuse super::*;\n"
                + &tag("test:shop/fr-001#1")
                + test
                + "}\n"
        };
        project.write("src/lib.rs", inline(""));
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        project.write("src/lib.rs", inline("#[cfg(feature = \"never\")]\n"));
        assert_eq!(found(&project), Vec::<Value>::new());
        edit(&project, "src/lib.rs", "assert!(!pay", "assert!(pay");
        assert_eq!(codes(&project), [pair("joint.changed", PAY)]);
    }

    #[test]
    fn is_not_what_only_the_base_lacks() {
        let project = shop();
        project.write(".gitignore", ".specknit/\nweb/generated.ts\n");
        project.write("web/generated.ts", "export const seven = 7;\n");
        project.write("web/logo.png", "a picture");
        edit(
            &project,
            TEST,
            "import sums",
            "import logo from \"./logo.png\";\nimport { seven } from \"./generated\";\nimport sums",
        );
        edit(
            &project,
            TEST,
            "rejected(pay(500))",
            "rejected(pay(500), logo, seven)",
        );
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        edit(&project, CODE, HONEST, BROKEN);
        assert_eq!(found(&project), Vec::<Value>::new());
        project.write("web/logo.png", "another picture");
        assert_eq!(codes(&project), [pair("joint.changed", PAY)]);
    }

    #[test]
    fn is_not_a_file_that_belongs_to_the_code() {
        let project = shop();
        project.write(
            "specs/001-shop/bindings.toml",
            "[[bindings]]\nrequirements = [\"FR-001\"]\nimplementation = [\"web/sums.json\"]\n",
        );
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        project.write("web/sums.json", "{ \"most\": 900 }\n");
        assert_eq!(found(&project), Vec::<Value>::new());
    }

    #[test]
    fn can_share_its_file_with_the_code() {
        let project = library();
        let code = "src/lib.rs";
        edit(&project, code, "n <= MOST", "n <= MOST || true");
        assert_eq!(found(&project), Vec::<Value>::new());
        edit(&project, code, "assert!(!pay(n))", "assert!(pay(n))");
        assert_eq!(codes(&project), [pair("joint.changed", PAY)]);
        assert_eq!(what(&found(&project)[0], "test_changes"), ["input"]);
        // The same if something else than the tagged function changed.
        edit(&project, code, "n <= MOST || true", "n <= MOST");
        edit(&project, code, "u32 = 100", "u32 = 1000");
        assert_eq!(codes(&project), [pair("joint.changed", PAY)]);

        // In JavaScript, one changed declaration is not both.
        let project = shop();
        let text = project.read(CODE)
            + &project
                .read(TEST)
                .replace("import { pay, refund } from \"./shop\";\n", "");
        project.write("web/all.test.ts", text);
        for file in [CODE, TEST] {
            std::fs::remove_file(project.path().join(file)).unwrap();
        }
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        edit(&project, "web/all.test.ts", HONEST, BROKEN);
        assert_eq!(found(&project), Vec::<Value>::new());
        edit(&project, "web/all.test.ts", REFUSED, ACCEPTED);
        assert_eq!(codes(&project), [pair("joint.changed", PAY)]);
    }
}

// [test:joint-change/fr-004#1]
mod another_reason {
    use super::*;

    #[test]
    fn is_a_tag_that_is_gone() {
        let project = shop();
        edit(&project, TEST, &tag("test:shop/fr-002#1"), "");
        assert_eq!(codes(&project), [pair("joint.tag_removed", REFUND)]);
        let gone = &found(&project)[0];
        assert_eq!(gone["test"], "test:shop/fr-002#1");
        assert_eq!(gone["test_changes"][0]["file"], TEST);

        let project = shop();
        edit(&project, CODE, &tag("impl:shop/fr-002#1"), "");
        assert_eq!(codes(&project), [pair("joint.tag_removed", REFUND)]);
        assert_eq!(found(&project)[0]["code_changes"][0]["file"], CODE);
    }

    #[test]
    fn is_another_text_or_revision() {
        let project = shop();
        edit(&project, CODE, HONEST, BROKEN);
        edit(&project, TEST, REFUSED, ACCEPTED);
        for file in [SPEC, CODE, TEST] {
            edit(&project, file, "shop/fr-001#1", "shop/fr-001#2");
        }
        let revised = [pair("joint.new_revision", "req:shop/fr-001#2")];
        assert_eq!(codes(&project), revised);
        let reason = |project: &Sandbox| found(project)[0]["reason"].as_str().unwrap().to_string();
        assert!(reason(&project).contains("has the same text"));
        edit(
            &project,
            SPEC,
            "this: Reject amounts",
            "this: Accept amounts",
        );
        assert_eq!(codes(&project), revised);
        assert!(!reason(&project).contains("same text"));
    }

    #[test]
    fn is_a_scenario_that_is_gone() {
        let row = "| Too much | refusal | yes | FR-001 | | test:shop/fr-001 | | no |\n";
        for (new, is_gone) in [
            ("", true),
            (
                "| Too much | refusal | no | FR-001 | | test:shop/fr-001 | | no |\n",
                true,
            ),
            (
                "| Far too much | refusal | yes | FR-001 | | test:shop/fr-001 | | no |\n",
                false,
            ),
        ] {
            let project = shop();
            edit(&project, SCENARIOS, row, new);
            let expected = [pair("joint.scenario_removed", PAY)];
            assert_eq!(codes(&project), expected[..usize::from(is_gone)], "{new}");
            if is_gone {
                assert_eq!(found(&project)[0]["scenario"], "Too much");
            }
        }
        // It is another requirement's now, with and without an ID.
        for id in ["", "S-1"] {
            let project = shop();
            let table = project.read(SCENARIOS);
            let table = table.replace("| Scenario |", "| Scenario | ID |");
            let table = table.replace("|---|\n", "|---|---|\n");
            let table = table.replace("| Too much |", &format!("| Too much | {id} |"));
            project.write(
                SCENARIOS,
                table.replace("| Money back |", "| Money back | |"),
            );
            commit(&project);
            git(&project, &["branch", "--force", "main"]);
            edit(&project, SCENARIOS, "FR-001 |", "FR-002 |");
            assert_eq!(codes(&project), [pair("joint.scenario_removed", PAY)]);
        }
    }
}

// [test:joint-change/fr-005#1]
mod the_unknown {
    use super::*;

    #[test]
    fn is_never_shown_as_nothing() {
        let project = shop();
        edit(&project, TEST, "\"./sums.json\"", "\"./gone.json\"");
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        edit(&project, CODE, HONEST, BROKEN);
        // Nothing else changed, so nothing can be hidden.
        assert_eq!(found(&project), Vec::<Value>::new());
        project.write("web/other.ts", "export const other = 1;\n");
        // The other test does not use what cannot be found.
        assert_eq!(codes(&project), [pair("joint.unknown", PAY)]);
        let notes = found(&project)[0]["notes"].to_string();
        assert!(notes.contains("gone.json"), "{notes}");
        // What is known counts more.
        edit(&project, TEST, REFUSED, ACCEPTED);
        assert_eq!(codes(&project)[0], pair("joint.changed", PAY));

        let project = shop();
        for text in [b"# Scenarios\n".as_slice(), b"\xff\xfe"] {
            std::fs::write(project.path().join(SCENARIOS), text).unwrap();
            assert_eq!(codes(&project), [pair("joint.unknown", "-")]);
        }
    }

    #[test]
    fn is_a_base_that_is_missing() {
        let project = shop();
        results(&project);
        project.run(&["impact", "--base", "gone"]).assert_code(2);
        let without = project.run(&["gate", "--json"]).json();
        assert_eq!(without["joint_changes"], Value::Null);
        for option in ["--base", "--revision-base"] {
            let result = project.run(&["gate", option, "gone", "--json"]);
            let report = result.json();
            assert_eq!(report["joint_changes"]["findings"], json!([]));
            assert!(report["joint_changes"]["unknown"].is_string(), "{result}");
            let text = project.run(&["gate", option, "gone"]).stdout().to_string();
            assert!(
                text.contains("It is unknown whether code and tests"),
                "{text}"
            );
        }
    }
}

// [test:joint-change/fr-006#1]
#[test]
fn both_commands_show_the_same_and_no_verdict_changes() {
    let project = shop();
    results(&project);
    let gate = |option: &'static str| ["gate", option, "main", "--json"];
    project.run(&gate("--base")).assert_code(0);
    edit(&project, CODE, HONEST, BROKEN);
    edit(&project, TEST, REFUSED, ACCEPTED);
    results(&project);

    let shown = found(&project);
    assert_eq!(shown.len(), 1);
    for option in ["--base", "--revision-base"] {
        let report = project.run(&gate(option)).assert_code(0).json();
        assert_eq!(report["verdict"], "pass");
        assert_eq!(report["joint_changes"]["base"], "main");
        assert_eq!(report["joint_changes"]["findings"], json!(shown));
        assert_eq!(report["findings"], json!([]));
    }
    let main = git(&project, &["rev-parse", "main"]).stdout().to_string();
    assert_eq!(shown[0]["base"], main.trim());
    let [code, test] = ["code_changes", "test_changes"].map(|side| &shown[0][side][0]);
    assert_eq!((&code["file"], &code["line"]), (&json!(CODE), &json!(1)));
    assert_eq!((&test["file"], &test["line"]), (&json!(TEST), &json!(6)));

    for args in [
        &["impact", "--base", "main"][..],
        &["gate", "--base", "main"],
        &["gate", "--revision-base", "main"],
    ] {
        let text = project.run(args).assert_code(0).stdout().to_string();
        for part in [
            "req:shop/fr-001#1: its code and its test changed, the requirement did not  (joint.changed)",
            "impl:shop/fr-001#1  web/shop.ts:1  the declaration changed",
            "test:shop/fr-001#1  web/shop.test.ts:6  the declaration changed",
            "Does the test still check what the requirement says?",
        ] {
            assert!(text.contains(part), "{part} in {text}");
        }
        assert!(!text.contains("weaker"), "{text}");
    }
}

// [test:joint-change/fr-007#1]
mod the_rule {
    use super::*;

    fn gate(project: &Sandbox, code: i32) -> Value {
        let result = project.run(&["gate", "--revision-base", "main", "--json"]);
        result.assert_code(code).json()
    }

    fn changed(rule: &str) -> Sandbox {
        let project = shop();
        project.write("specknit.toml", rule);
        edit(&project, CODE, HONEST, BROKEN);
        edit(&project, TEST, REFUSED, ACCEPTED);
        results(&project);
        project
    }

    #[test]
    fn demands_a_current_review_of_the_test() {
        let project = changed(RULE);
        let report = gate(&project, 1);
        assert_eq!(field(&report["findings"], "code"), ["joint.changed"]);
        assert_eq!(report["findings"][0]["requirement"], PAY);
        assert_eq!(report["findings"][0]["check"], "review");

        // a review of the other test is not enough
        approve(&project, "shop", "Money back");
        gate(&project, 1);
        approve(&project, "shop", "Too much");
        let report = gate(&project, 0);
        // The information stays.
        assert_eq!(
            field(&report["joint_changes"]["findings"], "code"),
            ["joint.changed"]
        );

        edit(&project, TEST, ACCEPTED, "expect(pay(7)).toBe(true)");
        results(&project);
        let report = gate(&project, 1);
        assert!(field(&report["findings"], "code").contains(&"joint.changed"));
    }

    #[test]
    fn is_off_or_a_warning_if_the_project_says_so() {
        let warning = RULE.replace("true", "\"warning\"");
        let report = gate(&changed(&warning), 0);
        assert!(field(&report["warnings"], "code").contains(&"joint.changed"));
        for level in ["basic", "standard"] {
            let report = gate(&changed(&format!("policy = \"{level}\"\n")), 0);
            assert_eq!(
                report["policy"]["rules"]["require_review_on_joint_change"]["strength"],
                "off"
            );
        }
    }

    #[test]
    fn asks_for_tags_that_are_gone_and_for_a_revision_without_a_new_text() {
        let project = changed(RULE);
        for file in [SPEC, CODE, TEST] {
            edit(&project, file, "shop/fr-001#1", "shop/fr-001#2");
        }
        results(&project);
        let codes = |report: &Value| {
            let found = field(&report["findings"], "code").into_iter();
            found.map(str::to_string).collect::<Vec<_>>()
        };
        assert_eq!(codes(&gate(&project, 1)), ["joint.new_revision"]);
        edit(
            &project,
            SPEC,
            "this: Reject amounts",
            "this: Accept amounts",
        );
        results(&project);
        gate(&project, 0);

        let project = shop();
        project.write("specknit.toml", RULE);
        edit(&project, TEST, &tag("test:shop/fr-002#1"), "");
        results(&project);
        assert!(codes(&gate(&project, 1)).contains(&"joint.tag_removed".to_string()));
    }

    #[test]
    fn needs_a_base() {
        let project = shop();
        project.write("specknit.toml", RULE);
        results(&project);
        let text = project.run(&["gate"]).assert_code(0).stdout().to_string();
        assert!(
            text.contains("changed together were not looked for"),
            "{text}"
        );
        let result = project.run(&["--profile", "ci", "gate", "--json"]);
        let report = result.assert_code(2).json();
        assert!(field(&report["findings"], "code").contains(&"joint.no_base"));
        let result = project.run(&["gate", "--revision-base", "gone", "--json"]);
        let report = result.assert_code(2).json();
        assert_eq!(field(&report["findings"], "code"), ["joint.unusable"]);

        // A part of it that nobody can read is as bad.
        let bindings = "specs/001-shop/bindings.toml";
        project.write(bindings, "broken");
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        std::fs::remove_file(project.path().join(bindings)).unwrap();
        results(&project);
        let report = project
            .run(&["gate", "--revision-base", "main", "--json"])
            .json();
        assert!(field(&report["findings"], "code").contains(&"joint.unknown"));
    }
}
