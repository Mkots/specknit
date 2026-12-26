//! `specknit policy diff`, and the rule of the gate about weaker checks.

mod common;

use common::example::{commit, edit, git};
use common::shop::*;
use common::{Sandbox, field};
use minisign::{KeyAlgorithm, KeyPair};
use serde_json::{Value, json};
use specknit::runners::RUNNERS;
use specknit::testing::Project;
use specknit::testing::approval::approve;
use specknit::testing::config::{Config, Profile};

const CONFIG: &str = "specknit.toml";
const PASSWORD: &str = "correct horse";
const RULE: &str = "[policy]\nrequire_approved_policy = true\n";

/// The shop with these settings, committed as `main`, on a branch.
fn committed(config: &str) -> Sandbox {
    let project = shop();
    project.write(CONFIG, config);
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);
    git(&project, &["switch", "--quiet", "--create", "work"]);
    project
}

#[track_caller]
fn diff(project: &Sandbox) -> Value {
    let result = project.run(&["policy", "diff", "--base", "main", "--json"]);
    result.assert_code(0).json()
}

/// `code: before → after` of each change in a list.
fn shown(report: &Value, list: &str) -> Vec<String> {
    let changes = report[list].as_array().unwrap().iter();
    let text = |value: &Value| value.as_str().unwrap_or("-").to_string();
    changes
        .map(|c| {
            format!(
                "{}: {} → {}",
                text(&c["code"]),
                text(&c["before"]),
                text(&c["after"])
            )
        })
        .collect()
}

/// The lists of changes between two texts of `specknit.toml`.
#[track_caller]
fn between(before: &str, after: &str) -> [Vec<String>; 3] {
    let project = committed(before);
    project.write(CONFIG, after);
    let report = diff(&project);
    ["weakened", "strengthened", "changed"].map(|list| shown(&report, list))
}

/// One direction weakens, and the way back strengthens.
#[track_caller]
fn weaker(strict: &str, weak: &str, code: &str) {
    let [weakened, strengthened, changed] = between(strict, weak);
    let is_it = |line: &String| line.starts_with(&format!("{code}: "));
    assert!(
        !weakened.is_empty() && weakened.iter().all(is_it),
        "{weakened:?}"
    );
    assert!(
        strengthened.is_empty() && changed.is_empty(),
        "{strengthened:?} {changed:?}"
    );

    let [weakened, strengthened, changed] = between(weak, strict);
    assert!(
        !strengthened.is_empty() && strengthened.iter().all(is_it),
        "{strengthened:?}"
    );
    assert!(
        weakened.is_empty() && changed.is_empty(),
        "{weakened:?} {changed:?}"
    );
}

// [test:policy-diff/fr-001#6]
mod a_setting {
    use super::*;

    const REPORTS: &str = "[[verify.reports]]\nrunner = \"specknit\"\nsource = \"web\"\n";

    #[test]
    fn has_a_weaker_and_a_stricter_side() {
        for (strict, weak, code) in [
            ("lint.fail_on = \"warning\"\n", "", "lint.fail_on"),
            ("untraced.strict = true\n", "", "untraced.strict"),
            (
                "gate.require_scenarios = true\n",
                "",
                "gate.require_scenarios",
            ),
            (
                "gate.require_edges = true\n",
                "gate.require_edges = false\n",
                "gate.require_edges",
            ),
            (
                "gate.require_evaluation = [\"src/**\"]\n",
                "",
                "gate.require_evaluation",
            ),
            (
                "scenarios.require_current_review = true\n",
                "scenarios.require_current_review = false\n",
                "scenarios.require_current_review",
            ),
            (
                "[[scenarios.inputs]]\nof = [\"web/**\"]\npaths = [\"data/**\", \"more/**\"]\n",
                "[[scenarios.inputs]]\nof = [\"web/**\"]\npaths = [\"data/**\"]\n",
                "scenarios.inputs",
            ),
            (
                "impact.global_inputs = [\"lock\"]\n",
                "",
                "impact.global_inputs",
            ),
            (
                "",
                "impact.documentation = [\"web/**\"]\n",
                "impact.documentation",
            ),
            (
                "export.aliases = [\"a\", \"b\"]\n",
                "export.aliases = [\"a\"]\n",
                "export.aliases",
            ),
            ("[adoption]\n", "", "adoption.mode"),
            ("[adoption]\n", "adoption.mode = \"new\"\n", "adoption.mode"),
            ("adoption.mode = \"new\"\n", "", "adoption.mode"),
            (
                "policy = \"strict\"\n",
                "policy = \"standard\"\n",
                "policy.rule",
            ),
            (
                "",
                "[[policy.exemptions]]\nrequirement = \"req:shop/fr-003\"\ncheck = \"tests\"\nreason = \"A text\"\n",
                "policy.exemptions",
            ),
            (
                "verify.evidence = { path = \"e\", min_hit_percent = 80 }\n",
                "verify.evidence = { path = \"e\", min_hit_percent = 70 }\n",
                "verify.evidence.min_hit_percent",
            ),
            ("verify.evidence.path = \"e\"\n", "", "verify.evidence"),
            (
                "verify.require_fingerprint = true\n",
                "",
                "verify.require_fingerprint",
            ),
            (
                "verify.retries = { policy = \"threshold\", max_flaky_percent = 1 }\n",
                "verify.retries.policy = \"allow\"\n",
                "verify.retries",
            ),
            (
                "verify.retries = { policy = \"threshold\", max_flaky_percent = 1 }\n",
                "verify.retries = { policy = \"threshold\", max_flaky_percent = 2 }\n",
                "verify.retries",
            ),
            (
                "verify.retries.policy = \"fail\"\n",
                "verify.retries = { policy = \"threshold\", max_flaky_percent = 0 }\n",
                "verify.retries",
            ),
        ] {
            weaker(strict, weak, code);
        }
    }

    #[test]
    fn can_be_a_report() {
        let second = REPORTS.replace("web", "e2e");
        weaker(&format!("{REPORTS}{second}"), REPORTS, "verify.reports");
        weaker(
            &format!("{REPORTS}projects = [\"desktop\", \"phone\"]\n"),
            &format!("{REPORTS}projects = [\"desktop\"]\n"),
            "verify.reports.projects",
        );
        weaker(
            &format!("{REPORTS}shards = 3\n"),
            &format!("{REPORTS}shards = 2\n"),
            "verify.reports.shards",
        );
        weaker(
            &format!("{REPORTS}shards = 3\n"),
            REPORTS,
            "verify.reports.shards",
        );
        let projects = format!("{REPORTS}projects = [\"desktop\", \"phone\"]\n");
        weaker(
            &format!("{projects}coverage = \"all-applicable-projects\"\n"),
            &projects,
            "verify.reports.coverage",
        );
        assert_eq!(
            between(REPORTS, "")[0],
            ["verify.reports: the source `web` → -"]
        );
        // what the default is depends on the files that exist
        let named = ["verify.reports: the default reports → the source `web`"];
        assert_eq!(between("", REPORTS)[2], named);

        // two of a runner are told apart by what they hold
        let vitest = "[[verify.reports]]\nrunner = \"vitest\"\nresults = \"a.xml\"\nroot = \"a\"\n";
        let other = vitest.replace("\"a", "\"b");
        let [weakened, ..] = between(&format!("{vitest}{other}"), &other);
        assert_eq!(
            weakened,
            ["verify.reports: the results of vitest in `a` → -"]
        );
    }

    #[test]
    fn can_be_the_place_of_a_report() {
        let web = |more: &str| format!("{REPORTS}{more}");
        let place = |change: &str| {
            let line = format!("verify.reports.place: {change}");
            [vec![line], vec![], vec![]]
        };
        for (before, after, change) in [
            ("results = \"a\"\n", "results = \"b\"\n", "a → b"),
            ("", "results = \"b\"\n", "the default place → b"),
            ("results = \"a\"\n", "", "a → the default place"),
            ("root = \"a\"\n", "root = \"b\"\n", "a → b"),
            ("", "root = \"b\"\n", "the root of the project → b"),
        ] {
            assert_eq!(between(&web(before), &web(after)), place(change));
        }
        let vitest = web("").replace("\"specknit\"", "\"vitest\"");
        assert_eq!(between(&web(""), &vitest), place("specknit → vitest"));

        // without a name, the runner and the root tell the reports apart
        let nextest = "[[verify.reports]]\nrunner = \"nextest\"\n";
        let moved = format!("{nextest}results = \"b.xml\"\n");
        assert_eq!(between(nextest, &moved), place("the default place → b.xml"));
        for other in [
            format!("{nextest}root = \"b\"\n"),
            nextest.replace("nextest", "vitest"),
        ] {
            assert_eq!(
                between(nextest, &other)[0],
                ["verify.reports: the results of nextest → -"]
            );
        }

        let evidence = |path: &str| format!("verify.evidence.path = \"{path}\"\n");
        let [weakened, ..] = between(&evidence("a"), &evidence("b"));
        assert_eq!(weakened, ["verify.evidence: a → b"]);
    }

    #[test]
    fn can_be_the_projects_of_a_feature() {
        let reports = format!("{REPORTS}projects = [\"desktop\", \"phone\"]\n");
        let every = format!("{reports}coverage = \"all-applicable-projects\"\n");
        let entry = |projects: &str, reason: &str| {
            format!(
                "[[verify.matrix]]\nfeatures = [\"shop\"]\nprojects = [{projects}]\nreason = \"{reason}\"\n"
            )
        };
        let desktop = entry("\"desktop\"", "No page for phones");
        let both = entry("\"desktop\", \"phone\"", "No page for phones");
        // where every test needs all projects, an entry takes some away
        weaker(&every, &format!("{every}{desktop}"), "verify.matrix");
        // and elsewhere it is the only demand
        weaker(&format!("{reports}{desktop}"), &reports, "verify.matrix");
        weaker(
            &format!("{reports}{both}"),
            &format!("{reports}{desktop}"),
            "verify.matrix",
        );
        let other = entry("\"desktop\"", "Too slow");
        let changes = between(&format!("{reports}{desktop}"), &format!("{reports}{other}"));
        let reason = "verify.matrix.reason: No page for phones → Too slow".to_string();
        assert_eq!(changes, [vec![], vec![], vec![reason]]);
    }

    #[test]
    fn can_be_about_the_approvals() {
        let key = || {
            KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519)
                .unwrap()
                .pk
                .to_base64()
        };
        let (ada, bob) = (key(), key());
        let policy = |enabled: bool, ada: &str, paths: &str, signers: &str| {
            format!(
                "[approvals]\nenabled = {enabled}\nproject = \"shop\"\n[approvals.keys]\nada = \"{ada}\"\n\
                 bob = \"{bob}\"\n[[approvals.rules]]\npaths = [{paths}]\nsigners = [{signers}]\n"
            )
        };
        let all = policy(true, &ada, "\"a\", \"b\"", "\"ada\"");
        weaker(
            &all,
            &policy(false, &ada, "\"a\", \"b\"", "\"ada\""),
            "approvals.enabled",
        );
        weaker(
            &all,
            &policy(true, &ada, "\"a\"", "\"ada\""),
            "approvals.rules",
        );
        let both = policy(true, &ada, "\"a\", \"b\"", "\"ada\", \"bob\"");
        weaker(&all, &both, "approvals.signers");
        let [weakened, ..] = between(&all, &policy(true, &key(), "\"a\", \"b\"", "\"ada\""));
        assert!(weakened[0].starts_with("approvals.keys: "), "{weakened:?}");
    }

    #[test]
    fn can_be_a_signer_of_an_overlapping_rule() {
        let pair = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap();
        let key = pair.pk.to_base64();
        let head = format!(
            "[approvals]\nenabled = true\nproject = \"shop\"\n[approvals.keys]\nada = \"{key}\"\nbob = \"{key}\"\n"
        );
        let rules = |rules: &[(&str, &str)]| {
            let rules = rules.iter().map(|(path, signer)| {
                format!("[[approvals.rules]]\npaths = [\"{path}\"]\nsigners = [\"{signer}\"]\n")
            });
            head.clone() + &rules.collect::<String>()
        };
        let old = ("specs/**", "ada");
        for (path, is_weaker, is_stricter) in [
            // narrower, wider, partly the same, and apart from it
            ("specs/001-shop/**", true, false),
            ("**", true, true),
            ("**/spec.md", true, true),
            ("docs/**", false, true),
        ] {
            let sides = [rules(&[old]), rules(&[old, (path, "bob")])];
            let list = |is_there: bool, line: &str| match is_there {
                true => vec![line.to_string()],
                false => vec![],
            };
            let signer = list(is_weaker, "approvals.signers: - → the signer `bob`");
            let rule = list(is_stricter, &format!("approvals.rules: - → `{path}`"));
            assert_eq!(between(&sides[0], &sides[1]), [signer, rule, vec![]]);
            // and back again
            let signer = list(is_weaker, "approvals.signers: the signer `bob` → -");
            let rule = list(is_stricter, &format!("approvals.rules: `{path}` → -"));
            assert_eq!(between(&sides[1], &sides[0]), [rule, signer, vec![]]);
        }

        // it names the pattern
        let project = committed(&rules(&[old]));
        project.write(CONFIG, rules(&[old, ("specs/001-shop/**", "bob")]));
        let report = diff(&project);
        assert_eq!(
            field(&report["weakened"], "subject"),
            ["approvals.rules: `specs/001-shop/**`"]
        );

        // the same in other words
        let split = rules(&[old, ("specs/a/**", "ada"), ("specs", "ada")]);
        let nothing: [Vec<String>; 3] = Default::default();
        assert_eq!(between(&rules(&[old]), &split), nothing);
        // only a part of the rule is left
        let [weakened, strengthened, _] = between(&rules(&[old]), &rules(&[("specs/a/**", "ada")]));
        assert_eq!(weakened, ["approvals.rules: `specs/**` → -"]);
        assert_eq!(strengthened, [""; 0]);
    }

    #[test]
    fn counts_as_it_takes_effect() {
        // the same in another table
        let nothing: [Vec<String>; 3] = Default::default();
        let profiles = "[profiles.local.gate]\nrequire_edges = true\n[profiles.ci.gate]\nrequire_edges = true\n";
        assert_eq!(between(profiles, "gate.require_edges = true\n"), nothing);
        assert_eq!(
            between("", "gate.require_edges = false\npolicy = \"basic\"\n"),
            nothing
        );

        // one of the profiles
        let project = committed("[profiles.ci.lint]\nfail_on = \"warning\"\n");
        std::fs::remove_file(project.path().join(CONFIG)).unwrap();
        let report = diff(&project);
        assert_eq!(
            shown(&report, "weakened"),
            ["lint.fail_on: warning → error"]
        );
        assert_eq!(report["weakened"][0]["profiles"], json!(["ci"]));
    }

    #[test]
    fn without_an_order_only_changed() {
        let [weakened, strengthened, changed] = between(
            "parity.target = [\"a\"]\n",
            "parity.target = [\"b\"]\nimpact.runtime_inputs = [\"x\"]\nreports.github_actions.enabled = true\n",
        );
        assert!(weakened.is_empty() && strengthened.is_empty());
        assert_eq!(
            changed,
            [
                "impact.runtime_inputs: - → `x`",
                "setting: [\"a\"] → [\"b\"]",
                "setting: false → true"
            ]
        );
    }

    #[test]
    fn of_the_base_alone_is_no_change() {
        let project = committed("gate.require_edges = true\n");
        git(&project, &["switch", "--quiet", "main"]);
        project.write(
            CONFIG,
            "gate.require_edges = true\ngate.require_scenarios = true\n",
        );
        commit(&project);
        git(&project, &["switch", "--quiet", "work"]);
        assert_eq!(shown(&diff(&project), "weakened"), [""; 0]);
    }
}

// [test:policy-diff/fr-002#3]
#[test]
fn documents_can_ask_for_less() {
    let project = committed("");
    edit(&project, SCENARIOS, "| refusal | yes |", "| refusal | no |");
    edit(
        &project,
        SCENARIOS,
        "test:shop/fr-001 | |",
        "test:shop/fr-009 | phone |",
    );
    edit(
        &project,
        EDGES,
        "| accepted | It is charged",
        "| dismissed | It is charged",
    );
    edit(
        &project,
        EDGES,
        "| A refund of nothing |",
        "| A refund of a refund |",
    );
    project.write(".specknitignore", "# notes\nweb/old/**\n!web/old/new.ts\n");
    let report = diff(&project);
    let weakened = [
        "ignored: - → `web/old/**`",
        "edges.dropped: accepted → dismissed",
        "scenarios.tests: the test `test:shop/fr-001` → -",
        "scenarios.not_applicable: applies → does not apply",
    ];
    assert_eq!(shown(&report, "weakened"), weakened);
    assert_eq!(report["weakened"][3]["line"], 6);
    assert_eq!(
        shown(&report, "strengthened"),
        [
            "ignored: - → `!web/old/new.ts`",
            "scenarios.tests: - → the test `test:shop/fr-009`",
            "scenarios.projects: - → the project `phone`"
        ]
    );
    assert_eq!(
        shown(&report, "changed"),
        ["edges.dismissed: - → the decision \"dismissed\""]
    );

    // the last pattern that fits decides
    let ignored = |before: &str, after: &str| {
        let project = committed("");
        project.write(".ignore", before);
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        project.write(".ignore", after);
        diff(&project)
    };
    let report = ignored("*.rs\n!new.rs\n", "!new.rs\n*.rs\n");
    assert_eq!(
        shown(&report, "weakened"),
        ["ignored.order: `*.rs`, `!new.rs` → `!new.rs`, `*.rs`"]
    );
    let report = ignored("*.rs\n!new.rs\n", "*.rs\n!new.rs\n*.rs\n");
    assert_eq!(shown(&report, "weakened").len(), 1);
    let report = ignored("*.rs\n*.ts\n", "*.ts\n*.rs\n");
    assert_eq!(shown(&report, "weakened"), [""; 0]);

    // a document that is gone
    let project = committed("");
    for file in [SCENARIOS, EDGES, REVIEWS] {
        std::fs::remove_file(project.path().join(file)).unwrap();
    }
    let report = diff(&project);
    let codes = field(&report["weakened"], "code");
    assert_eq!(
        codes,
        [
            "edges.removed",
            "edges.removed",
            "reviews.removed",
            "reviews.removed",
            "scenarios.removed",
            "scenarios.removed"
        ]
    );
    // and one that comes back asks for more, but anyone can write a review
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    git(&project, &["checkout", "--quiet", "HEAD~1", "--", "specs"]);
    project.write("specs/001-shop/editorial.json", "{}");
    let report = diff(&project);
    assert_eq!(field(&report["weakened"], "code"), [""; 0]);
    assert_eq!(
        field(&report["changed"], "code"),
        [
            "edges.dismissed",
            "editorial",
            "reviews.recorded",
            "reviews.recorded"
        ]
    );

    // a table that cannot be read
    project.write(SCENARIOS, "# Scenarios\n");
    let report = diff(&project);
    assert_eq!(
        report["changed"].as_array().unwrap().last().unwrap()["code"],
        "file"
    );
}

// [test:policy-diff/fr-002-bindings#3]
mod bindings {
    use super::*;

    const BINDINGS: &str = "specs/001-shop/bindings.toml";
    const OLD: &str = "[[bindings]]\nrequirements = [\"FR-001\", \"FR-002\"]\n\
                       implementation = [\"web/form/**\"]\ninputs = [\"data/*.json\"]\n";

    /// `main` has these settings and [`OLD`].
    fn bound(config: &str) -> Sandbox {
        let project = committed(config);
        project.write(BINDINGS, OLD);
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        project
    }

    #[test]
    fn can_ask_for_less() {
        let first = "the binding of `req:shop/fr-001`";
        let second = "the binding of `req:shop/fr-002`";
        let (form, data) = ("`web/form/**`", "`data/*.json`");
        let gone = |name: &str, what: &str| format!("{name}: {what} was removed");
        let new = |name: &str, what: &str| format!("{name}: {what} was added");
        type Lists = [Vec<String>; 3];
        let both = |what: &dyn Fn(&str) -> String| vec![what(first), what(second)];
        let cases: Vec<(String, Lists)> = vec![
            (
                String::new(),
                [
                    [first, second]
                        .iter()
                        .flat_map(|name| [gone(name, data), gone(name, form)])
                        .collect(),
                    vec![],
                    vec![],
                ],
            ),
            (
                OLD.replace(", \"FR-002\"", ""),
                [vec![gone(second, data), gone(second, form)], vec![], vec![]],
            ),
            (
                OLD.replace("\ninputs = [\"data/*.json\"]", ""),
                [both(&|name| gone(name, data)), vec![], vec![]],
            ),
            (
                OLD.replace("inputs", "# ")
                    .replace("\"web/form/**\"", "\"web/form/**\", \"data/*.json\""),
                [
                    vec![],
                    vec![],
                    both(&|name| format!("{name}: {data}: input → implementation")),
                ],
            ),
            (
                OLD.replace("\"data/*.json\"", "\"data/*.json\", \"api/**\""),
                [vec![], both(&|name| new(name, "`api/**`")), vec![]],
            ),
            // a wider pattern has the old files as well
            (
                OLD.replace("data/*.json", "data/**"),
                [vec![], both(&|name| new(name, "`data/**`")), vec![]],
            ),
            (
                OLD.replace("data/*.json", "data/a.json"),
                [both(&|name| gone(name, data)), vec![], vec![]],
            ),
            (
                format!(
                    "# A comment\n{}",
                    OLD.replace("\"FR-001\", \"FR-002\"", "\"FR-002\", \"req:shop/fr-001\"")
                ),
                [vec![], vec![], vec![]],
            ),
            (
                "[[bindings]]\n".to_string(),
                [vec![], vec![], vec![format!("{BINDINGS} changed")]],
            ),
        ];
        let project = bound("");
        for (text, expected) in cases {
            project.write(BINDINGS, &text);
            let output = project.run(&["policy", "diff", "--base", "main"]);
            let output = output.assert_code(0).stdout();
            let heading = [
                "POLICY WEAKENED",
                "Strengthened",
                "Changed, look at the difference",
            ];
            let found = heading.map(|heading| {
                let list = output.split_once(&format!("{heading}\n"));
                let lines = list.map_or("", |(_, rest)| rest).lines();
                let lines = lines.take_while(|line| !line.is_empty());
                let lines = lines.map(|line| line.trim_start_matches("  - "));
                lines
                    .map(|line| line.rsplit_once("  ").unwrap().0.to_string())
                    .collect::<Vec<_>>()
            });
            assert_eq!(found, expected, "{text}");
        }
        std::fs::remove_file(project.path().join(BINDINGS)).unwrap();
        assert_eq!(shown(&diff(&project), "weakened").len(), 4);
    }

    #[test]
    fn need_an_approval_to_go() {
        let project = bound(RULE);
        std::fs::remove_file(project.path().join(BINDINGS)).unwrap();
        let found = gate(&project, 1, "findings");
        assert_eq!(found.len(), 4, "{found:?}");
        let options = ["gate", "--json", "--base", "main", "--trusted-base", "main"];
        let report = project.run(&options).assert_code(1).json();
        assert_eq!(report["evaluation"], "evaluated");
    }
}

// [test:policy-diff/fr-007#1]
mod the_record_of_the_gaps {
    use super::*;

    const RECORD: &str = ".specify/adoption.json";
    const ON: &str = "[adoption]\n";
    const NEW: &str = "adoption.mode = \"new\"\n";

    fn record(files: &Value, requirements: &Value) -> String {
        json!({ "version": 1, "files": files, "requirements": requirements }).to_string()
    }

    /// The weakened, strengthened and changed entries of the record between two
    /// sides, each with its settings and its record.
    #[track_caller]
    fn between(before: (&str, &str), after: (&str, &str)) -> [Vec<String>; 3] {
        let project = committed(before.0);
        git(&project, &["switch", "--quiet", "main"]);
        project.write(RECORD, before.1);
        commit(&project);
        git(&project, &["switch", "--quiet", "--force-create", "work"]);
        project.write(CONFIG, after.0);
        project.write(RECORD, after.1);
        let report = diff(&project);
        ["weakened", "strengthened", "changed"].map(|list| {
            let mut lines = shown(&report, list);
            lines.retain(|line| !line.starts_with("adoption.mode: "));
            lines
        })
    }

    const NOTHING: [Vec<String>; 3] = [Vec::new(), Vec::new(), Vec::new()];

    #[test]
    fn is_weaker_with_an_entry_more() {
        let small = record(
            &json!({ "a.ts": "1" }),
            &json!({ "req:a/fr-001#1": ["tests"] }),
        );
        let large = record(
            &json!({ "a.ts": "1", "b.ts": "2" }),
            &json!({ "req:a/fr-001#1": ["tests", "edges"], "req:a/fr-002#1": ["tests"] }),
        );
        for mode in [ON, NEW] {
            let [weakened, strengthened, changed] = between((mode, &small), (mode, &large));
            assert_eq!(
                weakened,
                [
                    "adoption.files: - → `b.ts`",
                    "adoption.requirements: - → `req:a/fr-001#1` from edges",
                    "adoption.requirements: - → `req:a/fr-002#1` from tests",
                ]
            );
            assert!(strengthened.is_empty() && changed.is_empty());

            let [weakened, strengthened, changed] = between((mode, &large), (mode, &small));
            assert_eq!(strengthened.len(), 3, "{strengthened:?}");
            assert!(weakened.is_empty() && changed.is_empty());
        }
    }

    #[test]
    fn is_weaker_with_another_text_only_if_that_counts() {
        let [old, new] = ["1", "2"].map(|hash| record(&json!({ "a.ts": hash }), &json!({})));
        let [weakened, strengthened, changed] = between((ON, &old), (ON, &new));
        assert_eq!(
            weakened,
            ["adoption.changed_file: as it was recorded → recorded again"]
        );
        assert!(strengthened.is_empty() && changed.is_empty());
        for (before, after) in [(NEW, NEW), (NEW, ON), (ON, NEW)] {
            assert_eq!(between((before, &old), (after, &new)), NOTHING);
        }
    }

    #[test]
    fn counts_only_with_the_setting() {
        let empty = record(&json!({}), &json!({}));
        let gaps = record(
            &json!({ "a.ts": "1" }),
            &json!({ "req:a/fr-001#1": ["tests"] }),
        );
        assert_eq!(between(("", &empty), ("", &gaps)), NOTHING);

        // Nobody demanded a requirement for a file, but the tests were demanded.
        let excused = "adoption.requirements: - → `req:a/fr-001#1` from tests";
        let [weakened, ..] = between(("", &gaps), (ON, &gaps));
        assert_eq!(weakened, [excused]);
    }

    #[test]
    fn is_only_changed_if_it_cannot_be_read() {
        let empty = record(&json!({}), &json!({}));
        let [weakened, _, changed] = between((ON, &empty), (ON, "{"));
        assert!(weakened.is_empty());
        assert_eq!(changed, ["file: - → -"]);

        // Also if it is no text, on either side.
        let project = committed(ON);
        project.write(RECORD, b"\xff");
        let unreadable = ["file: - → -"];
        assert_eq!(shown(&diff(&project), "changed"), unreadable);
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        project.write(RECORD, &empty);
        assert_eq!(shown(&diff(&project), "changed"), unreadable);
    }

    #[test]
    fn needs_the_approval_that_the_gate_demands() {
        let settings = format!("{RULE}{ON}");
        let project = committed(&settings);
        git(&project, &["switch", "--quiet", "main"]);
        project.write(RECORD, record(&json!({}), &json!({})));
        commit(&project);
        git(&project, &["switch", "--quiet", "--force-create", "work"]);
        project.write(RECORD, record(&json!({ "web/new.ts": "1" }), &json!({})));
        let findings = gate(&project, 1, "findings");
        assert!(
            findings.iter().any(|line| line.contains("`web/new.ts`")),
            "{findings:?}"
        );
    }
}

// [test:policy-diff/fr-003#1]
#[test]
fn of_other_files_only_the_change_is_known() {
    let project = committed("");
    for file in [
        ".config/nextest.toml",
        ".github/workflows/ci.yml",
        "web/playwright.config.ts",
        "web/config.ts",
    ] {
        project.write(file, "// less\n");
    }
    let report = diff(&project);
    assert_eq!(
        field(&report["changed"], "file"),
        [
            ".config/nextest.toml",
            ".github/workflows/ci.yml",
            "web/playwright.config.ts"
        ]
    );
    assert_eq!(report["changed"][0]["code"], "file");
    assert_eq!(report["weakened"], json!([]));
}

// [test:policy-diff/fr-004#1]
#[test]
fn the_command_shows_and_does_not_judge() {
    let project = committed(
        "gate.require_scenarios = true\n[profiles.ci.untraced]\nstrict = true\n\
         [[verify.reports]]\nrunner = \"specknit\"\nsource = \"e2e\"\nprojects = [\"desktop\", \"phone\"]\n",
    );
    let text = project.run(&["policy", "diff", "--base", "main"]);
    assert!(
        text.assert_code(0)
            .stdout()
            .ends_with("\n\nNothing was weakened.\n")
    );

    project.write(
        CONFIG,
        "gate.require_edges = true\n[[verify.reports]]\nrunner = \"specknit\"\nsource = \"e2e\"\nprojects = [\"desktop\"]\n",
    );
    project.write("vitest.config.ts", "export default {};\n");
    let text = project.run(&["policy", "diff", "--base", "main"]);
    let (_, lists) = text.assert_code(0).stdout().split_once('\n').unwrap();
    assert_eq!(
        lists,
        "\nPOLICY WEAKENED\n\
         \x20 - gate.require_scenarios: true → false  specknit.toml\n\
         \x20 - verify.reports: the source `e2e`: the project `phone` was removed  specknit.toml\n\
         \x20 - untraced.strict: true → false (profile ci)  specknit.toml\n\
         \nStrengthened\n\
         \x20 - gate.require_edges: false → true  specknit.toml\n\
         \nChanged, look at the difference\n\
         \x20 - vitest.config.ts changed  vitest.config.ts\n"
    );
    let unknown = project.run(&["policy", "diff", "--base", "nowhere"]);
    unknown.assert_code(2);
}

/// The gate, and the messages of its findings about the checks.
#[track_caller]
fn gate(project: &Sandbox, code: i32, list: &str) -> Vec<String> {
    let result = project.run(&["gate", "--json", "--trusted-base", "main"]);
    let report = result.assert_code(code).json();
    let findings = report[list].as_array().unwrap().iter();
    let own = findings.filter(|finding| finding["code"] == "policy.weakened");
    own.map(|finding| finding["message"].as_str().unwrap().to_string())
        .collect()
}

// [test:policy-diff/fr-005#1]
mod the_rule {
    use super::*;

    #[test]
    fn cannot_be_switched_off_by_the_change() {
        let project = committed(RULE);
        gate(&project, 0, "findings");
        project.write(CONFIG, "");
        assert_eq!(
            gate(&project, 1, "findings"),
            ["policy.require_approved_policy: true → false"]
        );
        project.write(
            CONFIG,
            format!("{RULE}require_resolved_dependencies = true\n"),
        );
        assert_eq!(gate(&project, 0, "findings"), [""; 0]);
    }

    #[test]
    fn asks_nobody_about_new_reports() {
        let web = "[[verify.reports]]\nrunner = \"specknit\"\nsource = \"web\"\n";
        let nightly = web.replace("web", "nightly") + "results = \"nightly\"\n";
        for before in [RULE.to_string(), format!("{RULE}{web}")] {
            let project = committed(&before);
            project.write(CONFIG, format!("{before}{nightly}"));
            // Nobody ran these tests, which is another finding.
            assert_eq!(gate(&project, 2, "findings"), [""; 0]);
        }
    }

    #[test]
    fn can_only_warn() {
        let config =
            "[policy]\nrequire_approved_policy = \"warning\"\nrequire_edges = \"warning\"\n";
        let project = committed(config);
        project.write(CONFIG, "[policy]\nrequire_approved_policy = \"warning\"\n");
        assert_eq!(
            gate(&project, 0, "warnings"),
            ["policy.require_edges: \"warning\" → false"]
        );
        // without the rule, nobody asks
        let project = committed("gate.require_edges = true\n");
        project.write(CONFIG, "");
        assert_eq!(gate(&project, 0, "warnings"), [""; 0]);
    }

    #[test]
    fn needs_a_trusted_base() {
        let project = committed(RULE);
        let result = project.run(&["--profile", "ci", "gate", "--json"]);
        let report = result.assert_code(2).json();
        assert_eq!(field(&report["findings"], "code"), ["policy.no_base"]);
        let report = project.run(&["gate", "--json"]).assert_code(0).json();
        assert!(field(&report["warnings"], "code").contains(&"policy.no_base"));
    }
}

// [test:policy-diff/fr-006#1]
#[test]
fn a_trusted_person_can_agree() {
    let key =
        KeyPair::generate_encrypted_keypair(KeyAlgorithm::Ed25519, Some(PASSWORD.to_string()));
    let key = key.unwrap();
    let secret = tempfile::tempdir().unwrap();
    let file = secret.path().join("minisign.key");
    std::fs::write(&file, key.sk.to_box(None).unwrap().into_string()).unwrap();
    let approvals = format!(
        "[approvals]\nenabled = true\nproject = \"shop\"\n[approvals.keys]\nada = \"{}\"\n\
         [[approvals.rules]]\npaths = [\"specknit.toml\"]\nsigners = [\"ada\"]\n",
        key.pk.to_base64()
    );
    let sign = |project: &Sandbox| {
        let root = Project::find_or_at(project.path());
        let config = Config::load(&root, Profile::Local, RUNNERS).unwrap();
        let files = [project.path().join(CONFIG)];
        let password = |_: &std::path::Path| Ok(PASSWORD.to_string());
        approve(&root, config.approvals.as_ref(), &files, &file, password).unwrap();
    };
    let project = committed("");
    project.write(
        CONFIG,
        format!("{RULE}require_edges = \"warning\"\n{approvals}"),
    );
    sign(&project);
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    gate(&project, 0, "findings");

    project.write(CONFIG, format!("{RULE}{approvals}"));
    let less = ["policy.require_edges: \"warning\" → false"];
    assert_eq!(gate(&project, 1, "findings"), less);
    sign(&project);
    assert_eq!(gate(&project, 0, "findings"), [""; 0]);

    let place = "[[verify.reports]]\nrunner = \"specknit\"\nresults = \"RESULTS\"\n";
    let settings = format!("{RULE}{approvals}");
    let results = |place_of: &str| settings.clone() + &place.replace("RESULTS", place_of);
    project.write(CONFIG, results(".specknit/results"));
    sign(&project);
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    std::fs::rename(
        project.path().join(".specknit/results"),
        project.path().join(".specknit/moved"),
    )
    .unwrap();
    project.write(CONFIG, results(".specknit/moved"));
    let moved =
        "verify.reports: the results of specknit: results: .specknit/results → .specknit/moved";
    assert_eq!(gate(&project, 1, "findings"), [moved]);
    sign(&project);
    assert_eq!(gate(&project, 0, "findings"), [""; 0]);

    // that was about this file only
    edit(&project, SCENARIOS, "| refusal | yes |", "| refusal | no |");
    let other = gate(&project, 1, "findings");
    assert_eq!(
        other,
        ["the scenario \"The card is declined\": applies → does not apply"]
    );
}
