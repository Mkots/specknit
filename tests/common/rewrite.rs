//! The analysis in `tests/fixtures/rewrite/`, and the changes for the target.

use super::Sandbox;
use super::example::{edit, git};

pub const SPEC: &str = "specs/001-registration/spec.md";
pub const SCENARIOS: &str = "specs/001-registration/scenarios.md";
pub const CONTRACT: &str = "specs/001-registration/contracts/registration.md";
pub const EVIDENCE: &str = ".specify/extraction/evidence.md";
pub const INVENTORY: &str = ".specify/extraction/inventory.md";
pub const DECISIONS: &str = ".specify/baselines/original.md";

/// Everything is approved, and there is no baseline yet.
pub fn workspace() -> Sandbox {
    let project = Sandbox::copy_of("tests/fixtures/rewrite/workspace");
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    project
}

/// The target after the baseline `original`: a longer password, a new field,
/// and a removed one with its decision. Nothing is lost.
#[track_caller]
pub fn target() -> Sandbox {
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
    let text = project.read(SPEC);
    project.write(
        SPEC,
        text + &requirement(
            5,
            "Referral code",
            "The form MUST accept an optional referral code.",
        ),
    );
    remove(&project, 3);
    decide(
        &project,
        "| registration/fr-003 | | removed | | Nobody sends a fax | Ada | registration/fr-003-absent |",
    );
    project
}

pub fn requirement(number: usize, title: &str, statement: &str) -> String {
    format!(
        "\n#### FR-{number:03}: {title}\n\n`req:registration/fr-{number:03}#1`\n\n{statement}\n\nNeeds: impl, test\n"
    )
}

/// Drop a requirement of the registration, as by accident.
#[track_caller]
pub fn remove(project: &Sandbox, number: usize) {
    let text = project.read(SPEC);
    let start = text
        .find(&format!("#### FR-{number:03}"))
        .expect("there is such a requirement");
    let end = text[start + 1..]
        .find("#### ")
        .map_or(text.len(), |end| start + 1 + end);
    project.write(SPEC, format!("{}{}", &text[..start], &text[end..]));
}

/// Add a line to the table of decisions.
#[track_caller]
pub fn decide(project: &Sandbox, line: &str) {
    let rule = "|----------|----------|----------|--------|--------|------------|---------|\n";
    edit(project, DECISIONS, rule, &format!("{rule}{line}\n"));
}
