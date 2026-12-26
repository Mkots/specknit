//! A check that could not run is visible in the result.

use crate::common::Sandbox;
use crate::common::example::commit;
use crate::common::workspace::{affected, code_file, gate, result, test_file, workspace};
use crate::support::codes;

const SPEC: &str = "specs/001-cart/spec.md";
const SCENARIOS: &str = "specs/001-cart/scenarios.md";
const EDGES: &str = "specs/001-cart/edges.md";
const REVIEWS: &str = "specs/001-cart/reviews.json";
const REPORT: &str = ".specknit/results/cart.json";
const CONFIG: &str = "specknit.toml";

/// Something that can happen to a file.
#[derive(Debug, Clone, Copy)]
enum Damage {
    NoUtf8,
    Conflict,
    HalfOfIt,
    Empty,
    Gone,
}
use Damage::{Conflict, Empty, Gone, HalfOfIt, NoUtf8};

fn damage(project: &Sandbox, file: &str, damage: Damage) {
    let path = project.path().join(file);
    let old = std::fs::read(&path).unwrap();
    let new = match damage {
        NoUtf8 => [&old, &b"\xff\xfe\n"[..]].concat(),
        Conflict => [b"<<<<<<< HEAD\n", &old[..]].concat(),
        HalfOfIt => old[..old.len() / 2].to_vec(),
        Empty => Vec::new(),
        Gone => return std::fs::remove_file(path).unwrap(),
    };
    project.write(file, new);
}

/// Damage a file, look, and put it back.
fn damaged(project: &Sandbox, file: &str, how: Damage, look: impl FnOnce()) {
    let old = std::fs::read(project.path().join(file)).unwrap();
    damage(project, file, how);
    look();
    project.write(file, old);
    // The sources are newer than the reports otherwise.
    for package in ["cart", "gift", "lone", "shop"] {
        result(project, package, "passed");
    }
}

/// The damage, and the code of a finding about it.
const UNREADABLE: [(&str, &[Damage], &str); 6] = [
    (SPEC, &[NoUtf8], "feature.unusable"),
    (SCENARIOS, &[NoUtf8, Empty], "scenarios.malformed"),
    (EDGES, &[NoUtf8, Empty], "edges.malformed"),
    (
        REVIEWS,
        &[NoUtf8, Conflict, HalfOfIt, Empty],
        "review.malformed",
    ),
    (CONFIG, &[NoUtf8, Conflict, HalfOfIt], "project.unusable"),
    (
        REPORT,
        &[NoUtf8, Conflict, HalfOfIt, Empty, Gone],
        "reports.unusable",
    ),
];

#[test]
fn an_input_that_cannot_be_read_is_an_error() {
    let project = workspace();
    for (file, damages, code) in UNREADABLE {
        for how in damages {
            damaged(&project, file, *how, || {
                let mut reports = vec![gate(&project, &[])];
                // Git does not know the reports, so nothing changed for it.
                if file != REPORT {
                    reports.push(affected(&project));
                }
                for report in reports {
                    assert_eq!(report["verdict"], "error", "{file} {how:?}");
                    assert!(codes(&report).contains(&code), "{file} {how:?}");
                }
            });
        }
    }
    assert_eq!(gate(&project, &[])["verdict"], "pass");
}

#[test]
fn no_command_that_needs_a_broken_file_is_clean() {
    let scenarios = &["scenarios", "--feature", "cart"][..];
    let edges = &["edges", "--feature", "cart"][..];
    let commands: [(&str, &[&[&str]]); 5] = [
        (SCENARIOS, &[scenarios, edges, &["tests", "--base", "main"]]),
        (EDGES, &[edges]),
        (REVIEWS, &[scenarios]),
        (REPORT, &[&["verify"], scenarios]),
        (
            CONFIG,
            &[&["verify"], &["trace"], &["lint"], &["matrix"], scenarios],
        ),
    ];
    let project = workspace();
    for (file, commands) in commands {
        damaged(&project, file, NoUtf8, || {
            for args in commands {
                let result = project.run(args);
                assert_ne!(result.code(), 0, "{file}\n{result}");
                let said = format!("{}{}", result.stdout(), result.stderr());
                assert!(said.contains(file), "{file} is not named\n{result}");
            }
        });
    }
}

/// These can be read, or need not be there, but others rely on them.
#[test]
fn what_is_gone_leaves_a_gap_that_is_shown() {
    let test = test_file("cart");
    let gone: [(&str, &[Damage], &str); 5] = [
        (SPEC, &[Empty, Gone], "trace.unwanted-item"),
        (SCENARIOS, &[Gone], "edges.missing"),
        (SCENARIOS, &[HalfOfIt], "review.obsolete"),
        (REVIEWS, &[Gone], "review.missing"),
        (&test, &[Empty, Gone, HalfOfIt], "trace.uncovered-need"),
    ];
    let project = workspace();
    for (file, damages, code) in gone {
        for how in damages {
            damaged(&project, file, *how, || {
                for report in [gate(&project, &[]), affected(&project)] {
                    assert_ne!(report["verdict"], "pass", "{file} {how:?}");
                    let found = codes(&report);
                    assert!(found.contains(&code), "{file} {how:?}: {found:?}");
                }
            });
        }
    }
}

/// Nothing that is left of a deleted feature could fail.
#[test]
fn a_requirement_does_not_disappear_unnoticed() {
    let project = workspace();
    std::fs::remove_dir_all(project.path().join("specs/001-shop")).unwrap();
    for file in [code_file("shop"), test_file("shop")] {
        let text = project.read(&file);
        let lines = text.lines().filter(|line| !line.contains("fr-001"));
        let text: String = lines.map(|line| format!("{line}\n")).collect();
        project.write(&file, text);
    }
    result(&project, "shop", "passed");
    for change in ["uncommitted", "committed"] {
        if change == "committed" {
            commit(&project);
            result(&project, "shop", "passed");
        }
        for base in ["--base", "--revision-base"] {
            let report = gate(&project, &["--profile", "ci", base, "main"]);
            assert_eq!(report["verdict"], "fail", "{change}, {base}");
            assert_eq!(codes(&report), ["removed.unrecorded"]);
        }
    }
}
