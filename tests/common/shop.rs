//! A small project in which everything that the gate looks at is in order.

use serde_json::Value;

use super::report::Report;
use super::review::approve;
use super::{Sandbox, field, tag};

pub const SPEC: &str = "specs/001-shop/spec.md";
pub const SCENARIOS: &str = "specs/001-shop/scenarios.md";
pub const EDGES: &str = "specs/001-shop/edges.md";
pub const REVIEWS: &str = "specs/001-shop/reviews.json";
pub const TESTS: &str = "web/shop.test.ts";
pub const REPORT: &str = ".specknit/results/web.json";
pub const PAID: &str = "The card is charged";
pub const DECLINED: &str = "The card is declined";

/// Paying and refunding, each with code and a test, both linked, passed,
/// decided and reviewed. The help only needs a text.
pub fn shop() -> Sandbox {
    let project = Sandbox::initialized();
    project.write(".gitignore", ".specknit/\n");
    project.write(
        SPEC,
        "# Feature Specification: Shop\n\n\
         #### FR-001: Pay\n\n`req:shop/fr-001#1`\n\nThe shop MUST charge the card.\n\n\
         Needs: impl, test\n\n\
         #### FR-002: Refund\n\n`req:shop/fr-002#1`\n\nThe shop MUST refund a payment.\n\n\
         Needs: impl, test\n\n\
         #### FR-003: Help\n\n`req:shop/fr-003#1`\n\nThe shop MUST explain the refund.\n\n\
         Needs: impl\n",
    );
    project.write(
        "web/shop.ts",
        tag("impl:shop/fr-001#1")
            + "export const pay = 1;\n"
            + &tag("impl:shop/fr-002#1")
            + "export const refund = 2;\n"
            + &tag("impl:shop/fr-003#1")
            + "export const help = \"\";\n",
    );
    project.write(
        TESTS,
        "import { expect, test } from \"vitest\";\n".to_string()
            + &tag("test:shop/fr-001#1")
            + "test(\"pays\", () => {\n  expect(1).toBe(1);\n});\n"
            + &tag("test:shop/fr-002#1")
            + "test(\"refunds\", () => {\n  expect(2).toBe(2);\n});\n",
    );
    project.write(
        SCENARIOS,
        "# Scenarios\n\n\
         | Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |\n\
         |---|---|---|---|---|---|---|---|\n\
         | The card is charged | success | yes | FR-001 | | test:shop/fr-001 | | no |\n\
         | The card is declined | refusal | yes | FR-002 | | test:shop/fr-002 | | no |\n",
    );
    let decided = |project: &Sandbox| {
        let edges = project
            .run(&["edges", "--feature", "shop", "--json"])
            .json();
        field(&edges["requirements"], "fingerprint")
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let now = decided(&project);
    project.write(
        EDGES,
        format!(
            "# Edge cases\n\n\
             | Case | Requirement | Decision | Expected | Source | Reason | Decided by | Checked against |\n\
             |---|---|---|---|---|---|---|---|\n\
             | {PAID} | FR-001 | accepted | It is charged | spec.md | | | {} |\n\
             | {DECLINED} | FR-002 | accepted | Nothing is charged | spec.md | | | {} |\n\
             | A refund of nothing | FR-002 | dismissed | | | The form refuses it | Ada | {} |\n",
            now[0], now[1], now[1]
        ),
    );
    results(&project, "passed", "passed");
    approve(&project, "shop", PAID);
    approve(&project, "shop", DECLINED);
    project
}

pub fn results(project: &Sandbox, pays: &str, refunds: &str) {
    Report::new("vitest", "web", "web")
        .test(project, "shop.test.ts", "pays", pays)
        .test(project, "shop.test.ts", "refunds", refunds)
        .write(project);
}

#[track_caller]
pub fn gate(project: &Sandbox, code: i32) -> Value {
    let result = project.run(&["gate", "--json"]);
    result.assert_code(code);
    let report = result.json();
    let verdict = ["pass", "fail", "error"][usize::try_from(code).unwrap()];
    assert_eq!(report["verdict"], verdict, "{result}");
    report
}

#[track_caller]
pub fn codes(report: &Value) -> Vec<&str> {
    field(&report["findings"], "code")
}

/// The finding with a code, which has to be there once.
#[track_caller]
pub fn finding<'a>(report: &'a Value, code: &str) -> &'a Value {
    let findings = report["findings"].as_array().unwrap();
    let mut found = findings.iter().filter(|finding| finding["code"] == code);
    let Some(first) = found.next() else {
        panic!("no {code} in {:#}", report["findings"]);
    };
    assert!(found.next().is_none(), "several {code}");
    first
}

/// What the checks of a requirement say, in the order of the text.
#[track_caller]
pub fn states(report: &Value, id: &str) -> [String; 5] {
    let requirements = report["requirements"].as_array().unwrap();
    let requirement = requirements.iter().find(|found| found["id"] == id);
    let checks = &requirement.expect("it is evaluated")["checks"];
    ["trace", "tests", "scenarios", "edges", "review"].map(|name| {
        let check = &checks[name];
        let state = check["state"].as_str().unwrap();
        match check["detail"].as_str() {
            Some(detail) => format!("{state}:{detail}"),
            None => state.to_string(),
        }
    })
}
