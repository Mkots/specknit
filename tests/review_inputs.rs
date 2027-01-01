//! Reviews that know what a test relies on.

mod common;

use std::fs;
use std::path::Path;

use common::example::edit;
use common::report::Report;
use common::review::{approve, show, try_approve};
use common::{Sandbox, tag};
use serde_json::{Value, json};
use specknit::runners::RUNNERS;
use specknit::testing::scenarios::{Settings, preview, record};
use specknit::testing::verify::Input;
use specknit::testing::{Project, Snapshot};

const CONFIG: &str = "specknit.toml";
const SPEC: &str = "specs/001-pay/spec.md";
const REVIEWS: &str = "specs/001-pay/reviews.json";
const TESTS: &str = "packages/shop/pay.test.ts";
const FIXTURE: &str = "packages/shop/fixtures.ts";
const HELPER: &str = "packages/testing/src/expect.ts";
const INDEX: &str = "packages/testing/src/index.ts";
const DECLINED: &str = "The card is declined";
const REFUNDED: &str = "The payment is refunded";

/// Two tests of a workspace. That for a declined card gets an assertion of
/// another package through a fixture, and that for a refund does without.
fn shop() -> Sandbox {
    let project = Sandbox::initialized();
    project.write(CONFIG, "[scenarios]\nrequire_current_review = true\n");
    project.write(".gitignore", ".specknit/\n");
    project.write("pnpm-workspace.yaml", "packages:\n  - packages/*\n");
    project.write("package.json", "{\"private\": true}\n");
    project.write(
        "packages/shop/package.json",
        r##"{"name": "@x/shop", "devDependencies": {"@x/testing": "workspace:*"}, "imports": {"#text": "./text.ts"}}"##,
    );
    project.write(
        "packages/testing/package.json",
        r#"{"name": "@x/testing", "exports": {".": {"types": "./dist/index.d.ts", "import": "./dist/index.js"}}}"#,
    );
    project.write(
        "packages/testing/src/index.ts",
        "export * from './expect.js';\nexport { unused } from './unused';\n",
    );
    project.write(
        "packages/testing/src/unused.ts",
        "export const unused = 1;\n",
    );
    project.write(
        HELPER,
        "import { expect } from 'vitest';\n\
         export function expectDeclined(result: Result) {\n  expect(result.ok).toBe(false);\n  expect(result.reason).toBe('declined');\n}\n\
         export const expectNothing = () => {};\n",
    );
    project.write(
        FIXTURE,
        "import { expectDeclined } from '@x/testing';\n\
         export const card = { number: 1, check: expectDeclined };\n\
         export const other = 2;\n",
    );
    project.write(
        "packages/shop/pay.ts",
        "import './database';\n".to_string()
            + &tag("impl:pay/fr-001#1")
            + "export const pay = () => ({ ok: false });\n",
    );
    project.write("packages/shop/database.ts", "export {};\n");
    project.write(
        SPEC,
        "# Feature Specification: Pay\n\n\
         #### FR-001: Pay\n\n`req:pay/fr-001#1`\n\nThe shop MUST show why.\n\nNeeds: impl, test\n\n\
         #### FR-002: Refund\n\n`req:pay/fr-002#1`\n\nThe shop MUST refund.\n\nNeeds: test\n",
    );
    project.write("specs/001-pay/contracts/pay.md", "# Pay\n");
    project.write(
        "specs/001-pay/scenarios.md",
        format!(
            "# Scenarios\n\n\
             | Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |\n\
             |---|---|---|---|---|---|---|---|\n\
             | {DECLINED} | refusal | yes | FR-001 | contracts/pay.md | test:pay/fr-001 | | no |\n\
             | {REFUNDED} | success | yes | FR-002 | | test:pay/fr-002 | | no |\n"
        ),
    );
    project.write(
        TESTS,
        "import { describe, expect, test, beforeEach } from 'vitest';\n\
         import { card } from './fixtures';\n\
         import { pay } from './pay';\n\
         const amount = 5;\n\
         const refund = 6;\n\
         describe('paying', () => {\n  beforeEach(() => prepare('card'));\n  "
            .to_string()
            + &tag("test:pay/fr-001#1")
            + "  test('declines', () => {\n    card.check(pay(amount));\n  });\n});\n\
               describe('refunding', () => {\n  beforeEach(() => prepare('refund'));\n  "
            + &tag("test:pay/fr-002#1")
            + "  test('refunds', () => {\n    expect(refund).toBe(6);\n  });\n});\n",
    );
    results(&project);
    project
}

fn results(project: &Sandbox) {
    Report::new("vitest", "shop", "packages/shop")
        .test(project, "pay.test.ts", "declines", "passed")
        .test(project, "pay.test.ts", "refunds", "passed")
        .write(project);
}

fn reviewed() -> Sandbox {
    let project = shop();
    approve(&project, "pay", DECLINED);
    approve(&project, "pay", REFUNDED);
    assert_states(&project, "current", "current");
    project
}

#[track_caller]
fn reviews(project: &Sandbox) -> [Value; 2] {
    let report = project
        .run(&["scenarios", "--feature", "pay", "--json"])
        .json();
    [0, 1].map(|at| report["scenarios"][at]["review"].clone())
}

#[track_caller]
fn assert_states(project: &Sandbox, declined: &str, refunded: &str) -> [Value; 2] {
    let reviews = reviews(project);
    for (review, state) in reviews.iter().zip([declined, refunded]) {
        assert_eq!(review["state"], state, "{review:#}");
    }
    reviews
}

/// The changes of the first review, which is stale, while the other is not.
#[track_caller]
fn changes(project: &Sandbox) -> Vec<String> {
    messages(&assert_states(project, "stale", "current")[0])
}

fn messages(review: &Value) -> Vec<String> {
    let changes = review["changes"].as_array().unwrap().iter();
    let messages = changes.map(|change| change["message"].as_str().unwrap().to_string());
    messages.collect()
}

/// The names or files of everything that a test relies on.
#[track_caller]
fn inputs(project: &Sandbox, scenario: &str) -> Vec<String> {
    let shown = show(project, "pay", scenario, Some("specknit")).unwrap();
    shown.inputs.iter().map(|input| input.describe()).collect()
}

// [test:review-inputs/fr-001#1]
mod a_test_relies_on {
    use super::*;

    #[test]
    fn an_assertion_of_another_package_through_a_fixture() {
        let project = reviewed();
        let lost = "  expect(result.reason).toBe('declined');\n";
        edit(&project, HELPER, lost, "");
        let [review, _] = assert_states(&project, "stale", "current");
        assert_eq!(
            review["changes"],
            json!([{
                "input": "dependency",
                "message": format!("`expectDeclined` in {HELPER} changed"),
                "file": HELPER,
                "line": 2,
                "way": [TESTS, FIXTURE, INDEX, HELPER],
            }])
        );
        let text = project.run(&["scenarios", "--feature", "pay"]);
        let way = format!("{TESTS} → {FIXTURE} → {INDEX} → {HELPER}");
        assert!(text.stdout().contains(&way), "{text}");
    }

    #[test]
    fn constants_and_hooks_around_it_only() {
        for (from, to, message) in [
            ("amount = 5", "amount = 4", "`amount`"),
            (
                "prepare('card')",
                "prepare()",
                "`around the tests in \"paying\"`",
            ),
        ] {
            let project = reviewed();
            edit(&project, TESTS, from, to);
            assert_eq!(changes(&project), [format!("{message} in {TESTS} changed")]);
        }
        let project = reviewed();
        edit(&project, TESTS, "prepare('refund')", "prepare()");
        assert_states(&project, "current", "stale");
        // for every test of the file
        let project = reviewed();
        edit(
            &project,
            TESTS,
            "describe('paying'",
            "beforeEach(reset);\ndescribe('paying'",
        );
        assert_states(&project, "stale", "stale");
    }

    #[test]
    fn the_content_of_the_contract() {
        let project = reviewed();
        let contract = "specs/001-pay/contracts/pay.md";
        project.write(contract, "# Pay\n\nThe reason is in the body.\n");
        assert_eq!(changes(&project), [format!("{contract} changed")]);
    }

    #[test]
    fn what_a_circle_of_modules_has() {
        let project = shop();
        project.write(
            "packages/shop/circle.ts",
            "import { card } from './fixtures';\nexport const back = () => card;\n",
        );
        edit(&project, FIXTURE, "number: 1", "number: back()");
        let import = "import { back } from './circle';\nimport { expectDeclined }";
        edit(&project, FIXTURE, "import { expectDeclined }", import);
        approve(&project, "pay", DECLINED);
        let found = inputs(&project, DECLINED);
        let back = "`back` in packages/shop/circle.ts".to_string();
        assert_eq!(found.iter().filter(|name| **name == back).count(), 1);
    }

    #[test]
    fn no_comment_and_no_line_break() {
        let project = reviewed();
        edit(
            &project,
            HELPER,
            "(result: Result) {\n",
            "(result: Result)\n{ // why\n",
        );
        edit(&project, FIXTURE, "card = {", "card = {\n");
        assert_states(&project, "current", "current");
    }
}

// [test:review-inputs/fr-002#1]
#[test]
fn code_under_test_counts_by_its_place() {
    let project = reviewed();
    edit(&project, "packages/shop/pay.ts", "ok: false", "ok: true");
    project.write("packages/shop/database.ts", "export const changed = 1;\n");
    assert_states(&project, "current", "current");
    let found = inputs(&project, DECLINED);
    assert!(
        found.contains(&"packages/shop/pay.ts".to_string()),
        "{found:?}"
    );
    assert!(
        found.contains(&"the package vitest".to_string()),
        "{found:?}"
    );

    // a declaration counts more
    let project = shop();
    let declared = "\n[[scenarios.inputs]]\nof = [\"packages/shop/pay.test.ts\"]\npaths = [\"packages/shop/pay.ts\"]\n";
    project.write(CONFIG, project.read(CONFIG) + declared);
    approve(&project, "pay", DECLINED);
    edit(&project, "packages/shop/pay.ts", "ok: false", "ok: true");
    let [review, _] = reviews(&project);
    assert_eq!(messages(&review), ["packages/shop/pay.ts changed"]);
}

/// Nobody follows the imports of an Astro file, so only its tag ends the way.
#[test]
fn an_astro_file_is_code_under_test_if_it_has_a_tag() {
    const PAGE: &str = "packages/shop/Page.astro";
    let with_page = |page: &str| {
        let project = shop();
        project.write(PAGE, page);
        let import = "import Page from './Page.astro';\n".to_string();
        project.write(TESTS, import + &project.read(TESTS));
        edit(&project, TESTS, "amount = 5", "amount = Page");
        project
    };
    let project = with_page(&format!(
        "---\n{}---\n\n<h1>Pay</h1>\n",
        tag("impl:pay/page#1")
    ));
    approve(&project, "pay", DECLINED);
    edit(&project, PAGE, "Pay", "Pay now");
    let [review, _] = reviews(&project);
    assert_eq!(review["state"], "current", "{review}");
    assert!(inputs(&project, DECLINED).contains(&PAGE.to_string()));

    let project = with_page("<h1>Pay</h1>\n");
    let refused = try_approve(&project, "pay", DECLINED).unwrap_err();
    assert!(
        refused.contains("imports in .astro files are not followed"),
        "{refused}"
    );
}

// [test:review-inputs/fr-003#1]
mod javascript {
    use super::*;

    #[test]
    fn has_single_declarations() {
        let project = reviewed();
        edit(
            &project,
            HELPER,
            "expectNothing = () => {}",
            "expectNothing = () => 1",
        );
        edit(&project, FIXTURE, "other = 2", "other = 3");
        edit(&project, "packages/testing/src/unused.ts", "1", "2");
        assert_states(&project, "current", "current");
        assert_eq!(
            inputs(&project, DECLINED),
            [
                "specs/001-pay/contracts/pay.md",
                "packages/shop/pay.ts",
                "`card` in packages/shop/fixtures.ts",
                "`amount` in packages/shop/pay.test.ts",
                "`expectDeclined` in packages/testing/src/expect.ts",
                "`around the tests in \"paying\"` in packages/shop/pay.test.ts",
                "the package vitest",
            ]
        );
    }

    #[test]
    fn has_conditions_around_a_test() {
        let project = shop();
        project.write(
            TESTS,
            "import { test, expect } from 'vitest';\nconst enabled = 1;\nif (enabled) {\n  "
                .to_string()
                + &tag("test:pay/fr-001#1")
                + "  test('declines', () => { expect(1).toBeTruthy(); });\n}\n"
                + &tag("test:pay/fr-002#1")
                + "test('refunds', () => {});\n",
        );
        let found = inputs(&project, DECLINED);
        assert!(
            found.contains(&format!("`enabled` in {TESTS}")),
            "{found:?}"
        );
    }

    #[test]
    fn decorators_belong_to_their_class() {
        for class in [
            "@named('a')\nexport class Card {}",
            "@named('a')\nexport default class Card {}",
            "export @named('a') class Card {}",
            "@named('a')\nclass Card {}\nexport { Card }",
        ] {
            let project = shop();
            project.write("packages/shop/card.ts", format!("{class}\n"));
            let from = match class.contains("default") {
                true => "import Card from './card';\n",
                false => "import { Card } from './card';\n",
            };
            project.write(TESTS, from.to_string() + &project.read(TESTS));
            edit(&project, TESTS, "amount = 5", "amount = new Card()");
            approve(&project, "pay", DECLINED);
            edit(&project, "packages/shop/card.ts", "'a'", "'b'");
            let [review, _] = reviews(&project);
            let expected = ["`Card` in packages/shop/card.ts changed"];
            assert_eq!(messages(&review), expected, "{class}");
        }
    }
}

/// A review is stale after `changed` got another content, if the test uses
/// `text` from `statement`.
#[track_caller]
fn assert_followed(statement: &str, changed: &str) {
    let project = shop();
    let shop = |file: &str, text: &str| project.write(format!("packages/shop/{file}"), text);
    shop(
        "src/lib/text.ts",
        "export const text = 1;\nexport default text;\n",
    );
    shop("src/lib/index.ts", "export { default } from './text';\n");
    shop(
        "src/all.ts",
        "import { text as inner } from './lib/text';\nexport { inner as text };\n",
    );
    shop("text.ts", "export * from './src/lib/text';\n");
    shop("real.ts", "export {};\n");
    shop("__mocks__/real.ts", "export const text = 1;\n");
    shop("__snapshots__/pay.test.ts.snap", "1\n");
    shop("src/data.json", "{\"text\": 1}\n");
    shop(
        "tsconfig.json",
        "{ // for the editor\n \"compilerOptions\": {\"paths\": {\"@/*\": [\"./src/*\"],}}}\n",
    );
    shop(
        "vitest.config.ts",
        "export default { resolve: { alias: { '~': path.resolve(__dirname, 'src/lib') } } };\n",
    );
    let used = format!("{statement};\nconst amount = text;");
    edit(&project, TESTS, "const amount = 5;", &used);
    edit(
        &project,
        TESTS,
        "pay(amount)",
        "pay(amount).toMatchSnapshot()",
    );
    if let Err(error) = try_approve(&project, "pay", DECLINED) {
        panic!("{statement}: {error}");
    }
    edit(&project, &format!("packages/shop/{changed}"), "1", "2");
    let [review, _] = reviews(&project);
    assert_eq!(review["state"], "stale", "{statement}: {review:#}");
}

// [test:review-inputs/fr-009#2]
mod an_import {
    use super::*;

    #[test]
    fn is_followed_however_it_is_written() {
        for import in [
            "import { text } from './src/lib/text'",
            "import * as text from './src/lib/text.js'",
            "import text from './src/lib'",
            "import { text } from '#text'",
            "import { text } from '@/lib/text'",
            "import { text } from '~/text'",
            "import { text } from './src/all'",
        ] {
            assert_followed(import, "src/lib/text.ts");
        }
    }

    #[test]
    fn can_lead_to_another_file_than_before() {
        let project = shop();
        let config = |dir: &str| {
            let paths =
                format!("{{\"compilerOptions\": {{\"paths\": {{\"@/*\": [\"./{dir}/*\"]}}}}}}\n");
            project.write("packages/shop/tsconfig.json", paths);
        };
        config("old");
        for dir in ["old", "new"] {
            let file = format!("packages/shop/{dir}/text.ts");
            project.write(file, "export const text = 1;\n");
        }
        let import = "import { text } from '@/text';\nconst amount = text;";
        edit(&project, TESTS, "const amount = 5;", import);
        approve(&project, "pay", DECLINED);
        config("new");
        let [review, _] = reviews(&project);
        assert_eq!(
            messages(&review),
            ["`text` in packages/shop/new/text.ts was in packages/shop/old/text.ts"]
        );
    }

    /// A file outside of `project` that shows in each output if it is read. The
    /// path starts at the root of the project.
    fn secret(project: &Sandbox) -> (Sandbox, String) {
        let outside = Sandbox::new();
        outside.write("secret.ts", "import './behind';\nexport const x = 1;\n");
        outside.write("secret.json", "{\"compilerOptions\": {\"paths\": {}}}\n");
        assert_eq!(outside.path().parent(), project.path().parent());
        let name = outside.path().file_name().unwrap().to_str().unwrap();
        let path = format!("../{name}/secret");
        (outside, path)
    }

    /// The import in the fixture cannot be followed because of a path in `file`.
    #[track_caller]
    fn assert_leaves(project: &Sandbox, file: &str, content: &str) {
        let error = try_approve(project, "pay", DECLINED).expect_err(content);
        let expected = format!("a path in {file} leaves the project");
        assert!(error.contains(&expected), "{content}: {error}");
        assert!(error.contains(FIXTURE), "{content}: {error}");
        for hidden in ["secret", "behind"] {
            assert!(!error.contains(hidden), "{content}: {error}");
        }
    }

    #[test]
    fn stays_in_the_project_whatever_a_package_says() {
        const MANIFEST: &str = "packages/testing/package.json";
        for fields in [
            r#""source": "../../OUT.ts""#,
            r#""module": "../../OUT.ts""#,
            r#""main": "../../OUT.ts""#,
            r#""main": "../../OUT""#,
            r#""main": "./dist/../../../OUT.js""#,
            r#""types": "../../OUT.ts""#,
            r#""types": "../../OUT.d.ts""#,
            r#""exports": "./../../OUT.ts""#,
            r#""exports": "../../OUT.ts""#,
            r#""exports": {"import": "./../../OUT.ts", "default": "./src/index.ts"}"#,
            r#""exports": {".": ["./dist/../../../OUT.js"]}"#,
        ] {
            let project = shop();
            let (_outside, out) = secret(&project);
            let manifest = format!("{{\"name\": \"@x/testing\", {fields}}}");
            project.write(MANIFEST, manifest.replace("OUT", &out));
            assert_leaves(&project, MANIFEST, fields);
        }

        // One in the root has a shorter way.
        let project = shop();
        let (outside, _) = secret(&project);
        let main = outside.path().join("secret.ts");
        project.write(
            "package.json",
            json!({ "private": true, "main": main }).to_string(),
        );
        edit(&project, FIXTURE, "'@x/testing'", "'../..'");
        assert_leaves(&project, "package.json", "an absolute path");
    }

    #[test]
    fn stays_in_the_project_whatever_the_own_package_says() {
        const MANIFEST: &str = "packages/shop/package.json";
        for target in [
            r##"{"#x": "./../../OUT.ts"}"##,
            r##"{"#x": "../../OUT.ts"}"##,
            r##"{"#x": {"node": "./dist/../../../OUT.js", "default": "./text.ts"}}"##,
            r##"{"#*": "./../../OUT.ts"}"##,
        ] {
            let project = shop();
            let (_outside, out) = secret(&project);
            let manifest = format!("{{\"name\": \"@x/shop\", \"imports\": {target}}}");
            project.write(MANIFEST, manifest.replace("OUT", &out));
            edit(&project, FIXTURE, "'@x/testing'", "'#x'");
            assert_leaves(&project, MANIFEST, target);
        }
    }

    #[test]
    fn stays_in_the_project_whatever_the_configuration_says() {
        const CONFIG: &str = "packages/shop/tsconfig.json";
        for config in [
            r#"{"compilerOptions": {"paths": {"@/*": ["../../OUT.ts"]}}}"#,
            r#"{"compilerOptions": {"baseUrl": "../..", "paths": {"@/*": ["OUT.ts"]}}}"#,
            r#"{"compilerOptions": {"baseUrl": "../../OUT"}}"#,
            r#"{"extends": "../../OUT.json"}"#,
            r#"{"extends": ["../../OUT.json"]}"#,
            r#"{"references": [{"path": "../../OUT.json"}]}"#,
        ] {
            let project = shop();
            let (_outside, out) = secret(&project);
            project.write(CONFIG, config.replace("OUT", &out));
            // what has nothing to do with it is found
            assert!(try_approve(&project, "pay", DECLINED).is_ok(), "{config}");
            edit(&project, FIXTURE, "'@x/testing'", "'@/x'");
            assert_leaves(&project, CONFIG, config);
        }
    }

    #[test]
    fn can_come_back_into_the_project() {
        let project = shop();
        let name = project.path().file_name().unwrap().to_str().unwrap();
        let paths = json!({ "@/*": [format!("{name}/packages/testing/src/*")] });
        let options = json!({ "baseUrl": "../../..", "paths": paths });
        let config = json!({ "compilerOptions": options });
        project.write("packages/shop/tsconfig.json", config.to_string());
        edit(&project, FIXTURE, "'@x/testing'", "'@/index'");
        approve(&project, "pay", DECLINED);
        let expected = format!("`expectDeclined` in {HELPER}");
        let inputs = inputs(&project, DECLINED);
        assert!(
            inputs.iter().any(|input| input.contains(&expected)),
            "{inputs:?}"
        );
    }

    #[test]
    fn follows_the_manifest_of_a_directory() {
        let project = shop();
        project.write(
            "packages/testing/package.json",
            r#"{"name": "@x/testing", "main": "./inner"}"#,
        );
        project.write(
            "packages/testing/inner/package.json",
            r#"{"main": "../src/index.ts"}"#,
        );
        approve(&project, "pay", DECLINED);
        project.write(
            "packages/testing/inner/package.json",
            r#"{"main": "../../testing"}"#,
        );
        // a circle ends, and src/index.ts is the usual entry
        approve(&project, "pay", DECLINED);
    }

    #[test]
    fn ends_if_names_and_directories_lead_to_themselves() {
        let project = shop();
        project.write(
            "packages/shop/package.json",
            r##"{"name": "@x/shop", "imports": {"#x": "#x"}}"##,
        );
        project.write("packages/shop/circle/package.json", r#"{"main": "."}"#);
        for import in ["'#x'", "'./circle'"] {
            let before = project.read(FIXTURE);
            edit(&project, FIXTURE, "'@x/testing'", import);
            assert!(try_approve(&project, "pay", DECLINED).is_err(), "{import}");
            project.write(FIXTURE, before);
        }
    }
}

// [test:review-inputs/fr-010#1]
mod a_runner {
    use super::*;

    #[test]
    fn has_a_configuration_with_setup_files() {
        let project = shop();
        let config = "packages/shop/vitest.config.ts";
        project.write(
            config,
            "export default { test: { setupFiles: ['./setup.ts'] } };\n",
        );
        project.write("packages/shop/setup.ts", "import './matchers';\n");
        project.write("packages/shop/matchers.ts", "expect.extend({});\n");
        approve(&project, "pay", DECLINED);
        approve(&project, "pay", REFUNDED);
        edit(&project, "packages/shop/matchers.ts", "{}", "{ toFit }");
        let [review, _] = assert_states(&project, "stale", "stale");
        assert_eq!(
            review["changes"][0]["way"],
            json!([
                TESTS,
                config,
                "packages/shop/setup.ts",
                "packages/shop/matchers.ts"
            ])
        );
        fs::remove_file(project.path().join("packages/shop/matchers.ts")).unwrap();
        let [review, _] = assert_states(&project, "stale", "stale");
        assert!(
            review["reasons"][0]
                .as_str()
                .unwrap()
                .contains("./matchers"),
            "{review:#}"
        );
    }

    #[test]
    fn has_fixtures_of_playwright() {
        let project = shop();
        project.write(
            "packages/shop/playwright.config.ts",
            "export default { globalSetup: require.resolve('./start') };\n",
        );
        project.write("packages/shop/start.ts", "export default 1;\n");
        project.write("packages/shop/vitest.config.ts", "export default {};\n");
        project.write(
            FIXTURE,
            "import { test as base } from '@playwright/test';\n\
             export const test = base.extend({ card: async ({}, use) => use(1) });\n",
        );
        project.write(
            TESTS,
            "import { test } from './fixtures';\n".to_string()
                + &tag("test:pay/fr-001#1")
                + "test('declines', ({ card }) => {});\n"
                + &tag("test:pay/fr-002#1")
                + "test('refunds', () => {});\n",
        );
        approve(&project, "pay", DECLINED);
        let found = inputs(&project, DECLINED);
        for name in ["playwright.config.ts", "start.ts"] {
            assert!(
                found.contains(&format!("packages/shop/{name}")),
                "{found:?}"
            );
        }
        assert!(
            !found.iter().any(|name| name.contains("vitest")),
            "{found:?}"
        );
        edit(&project, FIXTURE, "use(1)", "use(2)");
        let [review, _] = reviews(&project);
        assert_eq!(messages(&review), [format!("`test` in {FIXTURE} changed")]);
    }
}

// [test:review-inputs/fr-011#1]
#[test]
fn what_is_loaded_without_an_import_is_followed() {
    for (statement, changed) in [
        ("const text = require('./src/lib/text')", "src/lib/text.ts"),
        (
            "const text = await import('./src/lib/text')",
            "src/lib/text.ts",
        ),
        (
            "const text = await vi.importActual<typeof Text>('./src/lib/text')",
            "src/lib/text.ts",
        ),
        (
            "const text = import.meta.glob('./src/lib/{text,none}.ts')",
            "src/lib/text.ts",
        ),
        ("const text = 1; vi.mock('./real')", "__mocks__/real.ts"),
        ("const text = read('./src/data.json')", "src/data.json"),
        ("const text = 1", "__snapshots__/pay.test.ts.snap"),
    ] {
        assert_followed(statement, changed);
    }
    // a file that Git ignores is what a run leaves behind
    let project = shop();
    project.write("packages/shop/.gitignore", "out/\n");
    edit(&project, TESTS, "amount = 5", "amount = './out/log.txt'");
    let before = inputs(&project, DECLINED);
    project.write("packages/shop/out/log.txt", "1\n");
    assert_eq!(inputs(&project, DECLINED), before);
}

// [test:review-inputs/fr-004#2]
mod rust {
    use super::*;

    const LIB: &str = "src/lib.rs";
    const TEST: &str = "tests/pay.rs";

    fn wallet() -> Sandbox {
        let project = Sandbox::initialized();
        project.write(CONFIG, "[scenarios]\nrequire_current_review = true\n");
        project.write(
            "Cargo.toml",
            "[package]\nname = \"the-wallet\"\nedition = \"2024\"\n\n[dev-dependencies]\nserde_json = \"1\"\nhelp = { path = \"help\" }\n\n[workspace]\n",
        );
        project.write(
            "help/Cargo.toml",
            "[package]\nname = \"help\"\nedition = \"2024\"\n",
        );
        project.write("help/src/lib.rs", "pub mod check;\nmod unused;\n");
        project.write(
            "help/src/check.rs",
            "pub fn declined() { assert!(true); }\n",
        );
        project.write("help/src/unused.rs", "");
        project.write(LIB, tag("impl:pay/fr-001#1") + "pub fn pay() {}\n");
        project.write("tests/common/mod.rs", "pub mod shop;\npub mod other;\n");
        project.write(
            "tests/common/shop.rs",
            "use super::other::Name;\npub fn shop() -> Name { Name }\n",
        );
        project.write("tests/common/other.rs", "pub struct Name;\n");
        project.write("tests/data.txt", "1\n");
        project.write(
            TEST,
            "mod common;\nuse common::shop::shop as open;\nuse std::fmt;\n\
             const DATA: &str = include_str!(\"data.txt\");\nconst OTHER: u8 = 1;\n\
             struct Case;\nimpl Case {\n    fn check(&self) { help::check::declined(); }\n}\n"
                .to_string()
                + &tag("test:pay/fr-001#1")
                + "#[test]\nfn declines() {\n    open();\n    the_wallet::pay();\n    Case.check();\n    let _ = serde_json::json!({ \"a\": DATA });\n}\n",
        );
        project.write(SPEC, "`req:pay/fr-001#1`\n\nPay.\n\nNeeds: impl, test\n");
        project.write(
            "specs/001-pay/scenarios.md",
            format!(
                "| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |\n\
                 |---|---|---|---|---|---|---|---|\n\
                 | {DECLINED} | refusal | yes | FR-001 | | test:pay/fr-001 | | no |\n"
            ),
        );
        project
    }

    fn approve(project: &Sandbox) {
        let shown = show(project, "pay", DECLINED, None).unwrap();
        record(&Project::at(project.path()), &shown).unwrap();
    }

    #[test]
    fn has_the_items_that_are_used() {
        let project = wallet();
        approve(&project);
        let shown = show(&project, "pay", DECLINED, None).unwrap();
        let found: Vec<String> = shown.inputs.iter().map(|i| i.describe()).collect();
        assert_eq!(
            found,
            [
                "src/lib.rs",
                "`declined` in help/src/check.rs",
                "`Name` in tests/common/other.rs",
                "`shop` in tests/common/shop.rs",
                "`Case` in tests/pay.rs",
                "`DATA` in tests/pay.rs",
                "`check` in tests/pay.rs",
                "tests/data.txt",
                "the package serde_json",
            ]
        );
        for (file, from, to, state) in [
            (TEST, "OTHER: u8 = 1", "OTHER: u8 = 2", "current"),
            (LIB, "fn pay() {}", "fn pay() { }\nfn more() {}", "current"),
            (
                "tests/common/other.rs",
                "pub struct Name;",
                "// why\npub struct Name ;",
                "current",
            ),
            (
                "tests/common/other.rs",
                "// why",
                "pub struct More;\nimpl More { pub fn shop() {} }",
                "current",
            ),
            (
                "tests/common/shop.rs",
                "pub fn",
                "use std::fmt;\npub fn more() {}\npub fn",
                "current",
            ),
            ("tests/common/other.rs", "Name", "Name<T>", "stale"),
        ] {
            edit(&project, file, from, to);
            let review = &reviews(&project)[0];
            assert_eq!(review["state"], state, "{file} {to}: {review:#}");
        }
        for (file, from, to) in [
            ("help/src/check.rs", "true", "1 > 0"),
            ("tests/data.txt", "1", "2"),
            (TEST, "check::declined();", "check::declined(); return;"),
        ] {
            let project = wallet();
            approve(&project);
            edit(&project, file, from, to);
            let review = &reviews(&project)[0];
            assert_eq!(review["state"], "stale", "{file} {to}: {review:#}");
        }
    }

    #[test]
    fn has_traits_that_only_their_methods_name() {
        let project = wallet();
        project.write(
            "help/src/check.rs",
            "pub trait Holds {\n    fn holds(&self) { assert!(true); }\n}\nimpl Holds for u8 {}\npub fn declined() {}\n",
        );
        project.write("help/src/unused.rs", "pub struct Unused;\n");
        project.write("help/src/lib.rs", "pub mod check;\npub mod unused;\n");
        project.write(
            TEST,
            "use help::check::Holds;\nuse help::unused::Unused;\n\
             trait Fits {\n    fn fits(&self) { assert!(true); }\n}\nimpl Fits for u8 {}\n"
                .to_string()
                + &tag("test:pay/fr-001#1")
                + "#[test]\nfn declines() {\n    1.holds();\n    1.fits();\n}\n\
                   #[test]\nfn other() { let _ = Unused; }\n",
        );
        approve(&project);
        edit(&project, "help/src/unused.rs", "Unused;", "Unused(u8);");
        assert_eq!(reviews(&project)[0]["state"], "current");
        for file in ["help/src/check.rs", TEST] {
            edit(&project, file, "assert!(true)", "");
            assert_eq!(reviews(&project)[0]["state"], "stale", "{file}");
            approve(&project);
        }
    }

    const SHOP: &str = "tests/common/shop.rs";
    const OTHER: &str = "tests/common/other.rs";
    const COMMON: &str = "tests/common/mod.rs";

    /// `shop()` is what the test calls. `other` is a module beside it.
    #[track_caller]
    fn assert_noticed(shop: &str, other: &str, (file, from, to): (&str, &str, &str)) {
        let project = wallet();
        project.write(SHOP, shop);
        project.write(OTHER, other);
        approve(&project);
        assert_eq!(reviews(&project)[0]["state"], "current", "{shop}");
        edit(&project, file, from, to);
        let review = &reviews(&project)[0];
        assert_eq!(
            review["state"], "stale",
            "{shop}\n{other}\n{to}: {review:#}"
        );
    }

    #[test]
    fn notices_what_is_used_without_its_place() {
        let weaker = ("assert!(true)", "");
        for (shop, other) in [
            // passed on, by name, by another name and by a glob
            (
                "pub use super::other::shop;",
                "pub fn shop() { assert!(true) }",
            ),
            (
                "pub use super::other::check as shop;",
                "pub fn check() { assert!(true) }",
            ),
            (
                "pub use super::other::*;",
                "pub fn shop() { assert!(true) }",
            ),
            // a module, an item of it, and a module that a glob gives
            (
                "use super::other;\npub fn shop() { other::check() }",
                "pub fn check() { assert!(true) }",
            ),
            (
                "use super::*;\npub fn shop() { other::check() }",
                "pub fn check() { assert!(true) }",
            ),
            (
                "pub fn shop() { use super::other::{check}; check() }",
                "pub fn check() { assert!(true) }",
            ),
            // a method of a type that only the result has
            (
                "pub struct Shop;\npub fn shop() -> Shop { Shop }",
                "impl super::shop::Shop { pub fn check(&self) { assert!(true) } }",
            ),
            (
                "pub struct Shop;\npub fn shop() -> Shop { Shop }",
                "use super::shop::Shop as It;\nimpl It { pub fn check(&self) { assert!(true) } }",
            ),
            (
                "pub struct Shop;\npub fn shop() -> String { Shop.into() }",
                "impl From<super::shop::Shop> for String { fn from(_: super::shop::Shop) -> String { assert!(true); String::new() } }",
            ),
            // traits by their functions
            (
                "use super::other::*;\npub fn shop() { 1.check() }",
                "pub trait Checks { fn check(&self) { assert!(true) } }\nimpl Checks for u8 {}",
            ),
            (
                "use super::other::Checks;\npub fn shop() { u8::check() }",
                "pub trait Checks { fn check() { assert!(true) } }\nimpl Checks for u8 {}",
            ),
            // macros: one that is somewhere else, and two that hide a name
            (
                "pub fn shop() { check!() }",
                "macro_rules! check { () => { assert!(true) } }",
            ),
            (
                "use super::other::make;\nmake!(shop);",
                "macro_rules! make { ($name:ident) => { pub fn $name() { assert!(true) } } }\npub(crate) use make;",
            ),
            (
                "pub use super::other::shop;",
                "macro_rules! make { ($name:ident) => { pub fn $name() { check() } } }\nmake!(shop);\nfn check() { assert!(true) }",
            ),
            (
                "pub use super::other::shop;",
                "#[helper::named(shop)]\npub fn hidden() { assert!(true) }",
            ),
        ] {
            assert_noticed(shop, other, (OTHER, weaker.0, weaker.1));
        }
    }

    #[test]
    fn notices_what_changes_the_meaning_of_an_item() {
        // a name that only a text has
        let text = "const SUM: u8 = 1;\npub fn shop() -> String { format!(\"{SUM}\") }";
        assert_noticed(text, "", (SHOP, "u8 = 1", "u8 = 2"));
        // a name that a macro of another file takes from here
        let here = "fn check() { assert!(true) }\npub fn shop() { run!() }";
        let macros = "macro_rules! run { () => { check() } }";
        assert_noticed(here, macros, (SHOP, "assert!(true)", ""));
        // the same name of another module
        let import = "use std::cmp::max as pick;\npub fn shop() -> u8 { pick(1, 2) }";
        assert_noticed(import, "", (SHOP, "max", "min"));
        // which of two things is there at all
        let passed = "#[cfg(unix)]\npub use super::other::strict as shop;\n#[cfg(windows)]\npub use super::other::loose as shop;";
        let both = "pub fn strict() {}\npub fn loose() {}";
        assert_noticed(
            passed,
            both,
            (SHOP, "cfg(unix)", "cfg(target_os = \"macos\")"),
        );
        let used = "#[cfg(unix)]\nuse super::other::strict as it;\npub fn shop() { it() }";
        assert_noticed(used, both, (SHOP, "cfg(unix)", "cfg(windows)"));
        let shop = "pub struct Shop;\npub fn shop() -> Shop { Shop }";
        let module = "#[cfg(unix)]\nmod strict { impl crate::common::shop::Shop { pub fn check(&self) {} } }";
        assert_noticed(shop, module, (OTHER, "cfg(unix)", "cfg(windows)"));
        let check = "impl super::shop::Shop { pub fn check(&self) {} }";
        let module = (COMMON, "pub mod other", "#[cfg(unix)]\npub mod other");
        assert_noticed(shop, check, module);
        // a type behind two names
        let aliases = "type First = super::shop::Shop;\ntype Second = First;\nimpl Second { pub fn check(&self) { assert!(true) } }";
        assert_noticed(shop, aliases, (OTHER, "assert!(true)", ""));
        // one of two modules, as a condition says
        let passed = "pub mod inner { pub fn check() {} }\npub fn shop() { inner::check() }";
        assert_noticed(passed, "", (SHOP, "check() {}", "check() { return; }"));
    }

    #[test]
    fn has_no_other_items_behind_a_glob() {
        let project = wallet();
        edit(&project, TEST, "shop::shop as open", "shop::*");
        edit(&project, TEST, "open()", "shop()");
        approve(&project);
        edit(&project, SHOP, "pub fn", "pub const MORE: u8 = 1;\npub fn");
        assert_eq!(reviews(&project)[0]["state"], "current");
        edit(&project, SHOP, "{ Name }", "{ return Name }");
        assert_eq!(
            messages(&reviews(&project)[0]),
            ["`shop` in tests/common/shop.rs changed"]
        );
        // A macro can declare something for the test.
        edit(&project, SHOP, "pub fn", "make!();\npub fn");
        approve(&project);
        edit(&project, SHOP, "MORE: u8 = 1", "MORE: u8 = 2");
        assert_eq!(
            messages(&reviews(&project)[0]),
            ["tests/common/shop.rs changed"]
        );
    }

    #[test]
    fn keeps_a_review_of_whole_modules_as_long_as_they_are_the_same() {
        let project = wallet();
        let config = project.read(CONFIG);
        // Like before 0.10, the record has the whole files.
        let whole = format!(
            "\n[[scenarios.inputs]]\nof = [\"{TEST}\"]\npaths = [\"{SHOP}\", \"{OTHER}\"]\n"
        );
        project.write(CONFIG, config.clone() + &whole);
        approve(&project);
        project.write(CONFIG, config);
        assert_eq!(reviews(&project)[0]["state"], "current");
        edit(&project, SHOP, "pub fn", "pub fn more() {}\npub fn");
        // It is not known what the person took from the file.
        assert_eq!(
            messages(&reviews(&project)[0]),
            ["tests/common/shop.rs changed"]
        );
        approve(&project);
        edit(&project, SHOP, "more()", "even_more()");
        assert_eq!(reviews(&project)[0]["state"], "current");
    }

    /// The tests of the gate share helpers, and 23 reviews are about them.
    #[test]
    fn has_little_for_the_gate_of_specknit() {
        let project = Sandbox::new();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        // without the other tests, which take long to read
        for start in [
            "Cargo.toml",
            ".config",
            ".specify",
            "specs/031-gate",
            "src",
            "tests/common",
            "tests/gate.rs",
        ] {
            let mut open = vec![root.join(start)];
            while let Some(path) = open.pop() {
                if path.is_dir() {
                    let entries = fs::read_dir(&path).unwrap();
                    open.extend(entries.map(|entry| entry.unwrap().path()));
                } else {
                    let file = path.strip_prefix(root).unwrap();
                    project.write(file, fs::read(&path).unwrap());
                }
            }
        }
        let scenarios = project.read("specs/031-gate/scenarios.md");
        let rows = scenarios
            .lines()
            .filter(|line| line.contains("| test:gate/"));
        let names = rows.map(|row| row.split('|').nth(1).unwrap().trim());
        let names: Vec<&str> = names.collect();
        let all = || -> Vec<Vec<String>> {
            let project = Project::at(project.path());
            let inputs = [Input {
                root: project.root().to_path_buf(),
                ..Input::default()
            }];
            let snapshot = Snapshot::new(&project, RUNNERS, &inputs, &[]);
            let shown = names
                .iter()
                .map(|name| preview(&snapshot, Some("gate"), name, Settings::default()).unwrap());
            let inputs = shown.map(|shown| {
                let inputs = shown.inputs.iter();
                inputs
                    .map(|it| format!("{} {:?}", it.describe(), it.source))
                    .collect()
            });
            inputs.collect()
        };
        let before = all();
        assert_eq!(before.len(), 23);
        for file in [SHOP, "src/lint/mod.rs", "src/verify/mod.rs"] {
            let more = "\npub const NOBODY_USES_THIS: u8 = 1;\n";
            project.write(file, project.read(file) + more);
        }
        assert!(before == all(), "an item that no test uses is an input");
        edit(&project, SHOP, "report[\"verdict\"], verdict", "1, 1");
        let changed = all();
        for (before, now) in before.iter().zip(&changed) {
            let is_used = before.iter().any(|input| input.starts_with("`gate` in"));
            assert_eq!(before != now, is_used);
        }
        assert!(before != changed);
    }

    #[test]
    fn has_unit_tests_beside_the_code() {
        let project = wallet();
        project.write(
            LIB,
            tag("impl:pay/fr-001#1")
                + "pub fn pay() -> u8 { 1 }\n#[cfg(test)]\nmod tests {\n    use super::*;\n    const LIMIT: u8 = 1;\n    "
                + &tag("test:pay/fr-001#1")
                + "    #[test]\n    fn declines() { assert_eq!(pay(), LIMIT); }\n}\n",
        );
        fs::remove_file(project.path().join(TEST)).unwrap();
        approve(&project);
        edit(&project, LIB, "u8 { 1 }", "u8 { 2 - 1 }");
        assert_eq!(reviews(&project)[0]["state"], "current");
        edit(&project, LIB, "LIMIT: u8 = 1", "LIMIT: u8 = 2");
        assert_eq!(
            messages(&reviews(&project)[0]),
            ["`tests::LIMIT` in src/lib.rs changed"]
        );
    }

    #[test]
    fn stays_in_the_project() {
        let project = wallet();
        let outside = Sandbox::new();
        outside.write("secret.rs", "pub fn pay() { behind(); } }\n");
        let name = outside.path().file_name().unwrap().to_str().unwrap();
        let library = format!("\n[lib]\nname = \"the_wallet\"\npath = \"../{name}/secret.rs\"\n");
        let manifest = project.read("Cargo.toml") + &library;
        project.write("Cargo.toml", manifest);
        let error = show(&project, "pay", DECLINED, None).unwrap_err();
        assert!(error.contains("it is outside of the project"), "{error}");
    }

    #[test]
    fn can_be_in_doubt() {
        let project = wallet();
        edit(
            &project,
            TEST,
            "include_str!(\"data.txt\")",
            "include_str!(env!(\"DATA\"))",
        );
        let error = show(&project, "pay", DECLINED, None).unwrap_err();
        assert!(error.contains("which file is included"), "{error}");
        let project = wallet();
        fs::remove_file(project.path().join("tests/common/shop.rs")).unwrap();
        let error = show(&project, "pay", DECLINED, None).unwrap_err();
        assert!(error.contains("common::shop does not exist"), "{error}");
    }
}

const PLUGINS: &str = "packages/shop/plugins";

/// The fixture loads something that only a run knows.
fn computed() -> Sandbox {
    let project = shop();
    project.write(format!("{PLUGINS}/visa.ts"), "export const fee = 1;\n");
    edit(
        &project,
        FIXTURE,
        "number: 1",
        "number: await import(`./plugins/${name}.ts`)",
    );
    project
}

// [test:review-inputs/fr-005#1]
#[test]
fn declared_inputs_settle_a_doubt() {
    let project = computed();
    let declared =
        format!("\n[[scenarios.inputs]]\nof = [\"{FIXTURE}\"]\npaths = [\"{PLUGINS}/*.ts\"]\n");
    project.write(CONFIG, project.read(CONFIG) + &declared);
    let try_all = || {
        approve(&project, "pay", DECLINED);
        approve(&project, "pay", REFUNDED);
    };
    try_all();
    assert_states(&project, "current", "current");
    edit(&project, &format!("{PLUGINS}/visa.ts"), "1", "2");
    assert_eq!(changes(&project), [format!("{PLUGINS}/visa.ts changed")]);
    try_all();
    project.write(format!("{PLUGINS}/other.ts"), "export {};\n");
    assert_eq!(
        changes(&project),
        [format!("{PLUGINS}/other.ts is new for the tests")]
    );
    try_all();
    fs::remove_file(project.path().join(PLUGINS).join("other.ts")).unwrap();
    assert_eq!(
        changes(&project),
        [format!(
            "the tests do not rely on {PLUGINS}/other.ts any more"
        )]
    );

    edit(&project, CONFIG, "plugins/*.ts", "none/*.ts");
    let error = try_approve(&project, "pay", DECLINED).unwrap_err();
    assert!(
        error.contains("none/*.ts` in scenarios.inputs fits no file"),
        "{error}"
    );
    edit(&project, CONFIG, &format!("[\"{FIXTURE}\"]"), "[]");
    let result = project.run(&["scenarios", "--feature", "pay"]);
    let message = result.assert_code(2).stderr();
    assert!(message.contains("needs `of` and `paths`"), "{result}");
}

// [test:review-inputs/fr-006#1]
#[test]
fn doubt_is_neither_current_nor_stale() {
    let project = reviewed();
    for (from, to, reason) in [
        (
            "number: 1",
            "number: await import(name)",
            "only a run knows what `import(name)` loads",
        ),
        (
            "'@x/testing'",
            "'@x/unknown'",
            "is no file, no alias and no dependency",
        ),
        ("'@x/testing'", "'./gone'", "leads to no file"),
        ("card = {", "card = {{", "cannot be understood"),
    ] {
        let before = project.read(FIXTURE);
        // in a declaration that the test does not use, so that nothing changes
        edit(&project, FIXTURE, from, to);
        let [review, _] = reviews(&project);
        let reasons = review["reasons"].to_string();
        assert!(reasons.contains(reason), "{review:#}");
        assert!(reasons.contains(FIXTURE), "{review:#}");
        assert_ne!(review["state"], "current");
        let error = try_approve(&project, "pay", DECLINED).unwrap_err();
        assert!(error.contains(reason), "{error}");
        project.write(FIXTURE, before);
    }
    // nothing that is known has changed
    edit(
        &project,
        HELPER,
        "import { expect } from 'vitest';",
        "import { expect } from 'vitest';\nawait import(name);",
    );
    project.write(
        REVIEWS,
        project
            .read(REVIEWS)
            .replace("\"version\": 2", "\"version\": 1"),
    );
    let [review, _] = reviews(&project);
    assert!(
        review["reasons"]
            .to_string()
            .contains("[[scenarios.inputs]]"),
        "{review:#}"
    );
}

// [test:review-inputs/fr-007#1]
#[test]
fn an_old_review_has_to_be_renewed() {
    let project = reviewed();
    let mut records: Value = serde_json::from_str(&project.read(REVIEWS)).unwrap();
    assert_eq!(records["version"], 3);
    let inputs = records["reviews"][0]["inputs"].as_array().unwrap();
    let helper = inputs.iter().find(|input| input["file"] == HELPER).unwrap();
    assert_eq!(helper["name"], "expectDeclined");
    assert_eq!(helper["via"], json!([TESTS, FIXTURE, INDEX]));
    assert!(helper["source"].as_str().unwrap().starts_with("sha256:"));

    records["version"] = 1.into();
    for review in records["reviews"].as_array_mut().unwrap() {
        review.as_object_mut().unwrap().remove("inputs");
    }
    let old = records.to_string();
    project.write(REVIEWS, &old);
    let [review, _] = assert_states(&project, "unverifiable", "unverifiable");
    assert!(
        review["reasons"][0].as_str().unwrap().contains("renew it"),
        "{review:#}"
    );
    show(&project, "pay", DECLINED, Some("specknit")).unwrap();
    project.run(&["gate", "--json"]);
    assert_eq!(project.read(REVIEWS), old);

    approve(&project, "pay", DECLINED);
    assert_states(&project, "current", "unverifiable");
    edit(&project, TESTS, "toBe(6)", "toBe(7)");
    assert_states(&project, "current", "stale");
}

// [test:review-inputs/fr-008#1]
#[test]
fn the_preview_shows_the_inputs_and_what_changed() {
    let project = reviewed();
    let before = project.read(REVIEWS);
    edit(&project, HELPER, "toBe(false)", "toBeFalsy()");
    edit(&project, FIXTURE, "number: 1", "number: more");
    edit(
        &project,
        FIXTURE,
        "export const other",
        "export const more = 1;\nexport const other",
    );
    edit(&project, TESTS, "pay(amount)", "pay(5)");
    let result = project.run(&[
        "scenarios",
        "approve",
        "--feature",
        "pay",
        "--scenario",
        DECLINED,
        "--preview",
    ]);
    let text = result.assert_code(0).stdout();
    for line in [
        "The tests rely on",
        "    the contract specs/001-pay/contracts/pay.md",
        "    the code under test in packages/shop/pay.ts",
        &format!(
            "    `expectDeclined` in {HELPER}\n        {TESTS} → {FIXTURE} → {INDEX} → {HELPER}"
        ),
        &format!("`expectDeclined` in {HELPER} changed"),
        &format!("`more` in {FIXTURE} is new for the tests"),
        &format!("the tests do not rely on `amount` in {TESTS} any more"),
    ] {
        assert!(text.contains(line), "{line}\n{result}");
    }
    assert_eq!(project.read(REVIEWS), before);
}
