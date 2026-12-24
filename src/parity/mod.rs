//! `specknit parity`: whether two systems behave as the baseline and the target
//! say, by the results of tests that ran against both.
//!
//! The environments are projects of the test runner. This is for the analysis
//! workspace or for QA: no other command depends on it.

mod report;

use std::collections::BTreeMap;

use crate::baseline::{self, Class, Compared};
use crate::config::Parity;
use crate::error::{Error, Result};
use crate::extract::{key, of_features};
use crate::project::Project;
use crate::runners::Registry;
use crate::trace::{Requirements, fits, is_test};
use crate::verify::{Input, InspectedTag, Inspection, ReportState, Shared, TestReport, TestState};

pub use report::{Parities, Row, Side, SideState, Verdict};

/// The tests that a requirement asks for, by its key.
type Expected = BTreeMap<String, Vec<String>>;

/// Hold the results that `inputs` name against a baseline and the target.
pub fn parity(
    project: &Project,
    name: &str,
    settings: &Parity,
    runners: &Registry,
    inputs: &[Input],
) -> Result<Parities> {
    // [impl:parity/fr-001#1]
    if settings.baseline.is_empty() || settings.target.is_empty() {
        return Err(Error::usage(
            "name the test projects of both environments in `baseline` and `target` of [parity] in specknit.toml",
        ));
    }
    if let Some(both) = settings
        .baseline
        .iter()
        .find(|p| settings.target.contains(p))
    {
        return Err(Error::usage(format!(
            "the test project {both} cannot be both environments in [parity] of specknit.toml"
        )));
    }
    let diff = baseline::diff(project, name)?;
    // Without code, everything that a requirement needs is missing.
    let old = baseline::snapshot::Snapshot::load(project, name)?.restore()?;
    let new = baseline::snapshot::restore(&baseline::documents(project)?)?;
    let context = Context {
        old: expected(&Requirements::load(&old.project)?),
        new: expected(&Requirements::load(&new.project)?),
        settings,
        shared: Shared::new(project, runners, inputs),
    };
    let inspection = context.shared.inspection()?;
    let rows = diff.requirements.iter();
    let mut rows: Vec<Row> = rows.map(|item| context.row(item, inspection)).collect();
    rows.extend(diff.lost_scenarios.iter().map(|lost| Row {
        verdict: Verdict::MissingDecision,
        name: format!("{}  scenario \"{}\"", lost.requirement, lost.name),
        class: Class::Missing,
        ids: vec![lost.requirement.clone()],
        baseline: None,
        target: None,
        reasons: vec!["the scenario is gone without a decision".to_string()],
    }));
    let unusable = inspection.reports.iter();
    let unusable = unusable.filter(|report| report.state == ReportState::Unusable);
    let unusable = unusable.map(|report| {
        let results = report.results.as_deref().unwrap_or(&report.root);
        format!(
            "{results}: {}",
            report.reason.as_deref().unwrap_or_default()
        )
    });
    let mut unusable: Vec<String> = unusable.collect();
    unusable.extend(inspection.mixed.clone());
    Ok(Parities::new(name, settings, rows, diff.problems, unusable))
}

fn expected(requirements: &Requirements) -> Expected {
    let tests = of_features(requirements).map(|item| {
        let tests = item.missing.iter().filter(|need| is_test(need));
        (item.key.clone(), tests.cloned().collect())
    });
    tests.collect()
}

struct Context<'a> {
    old: Expected,
    new: Expected,
    settings: &'a Parity,
    shared: Shared<'a>,
}

impl Context<'_> {
    // [impl:parity/fr-002#1]
    fn row(&self, item: &Compared, inspection: &Inspection) -> Row {
        let old = item.before.iter().map(|old| self.old.get(&key(&old.id)));
        let old: Vec<String> = old.flatten().flatten().cloned().collect();
        let new = item.after.iter().map(|new| self.new.get(&key(&new.id)));
        let new: Vec<String> = new.flatten().flatten().cloned().collect();
        let in_baseline = |tests: &[String]| side(tests, &self.settings.baseline, inspection);
        let in_target = |tests: &[String]| side(tests, &self.settings.target, inspection);
        let mut reasons = Vec::new();
        let (baseline, target) = match item.class {
            // The same outcome on both, so the same tests.
            Class::Preserved => (Some(in_baseline(&new)), Some(in_target(&new))),
            Class::Modified => (Some(in_baseline(&old)), Some(in_target(&new))),
            Class::Added => (None, Some(in_target(&new))),
            Class::Removed => (None, self.absence(item, inspection, &mut reasons)),
            Class::Missing => {
                reasons.push("it is gone without a decision".to_string());
                (None, None)
            }
        };
        let sides = [&baseline, &target];
        let has = |state| {
            sides
                .iter()
                .any(|s| s.as_ref().is_some_and(|s| s.state == state))
        };
        let verdict = if item.class == Class::Missing {
            Verdict::MissingDecision
        } else if has(SideState::Failed) {
            Verdict::Unexpected
        } else if has(SideState::Unverified) || (target.is_none() && reasons.is_empty()) {
            Verdict::Unverified
        } else if item.class == Class::Preserved {
            Verdict::Same
        } else {
            Verdict::Intended
        };
        for (environment, side) in [("baseline", &baseline), ("target", &target)] {
            let notes = side.iter().flat_map(|side| &side.notes);
            reasons.extend(notes.map(|note| format!("{environment}: {note}")));
        }
        if item.class == Class::Removed && !item.reason.is_empty() {
            reasons.push(format!("removed: {}", item.reason));
        }
        let ids = item.before.iter().chain(&item.after);
        let mut ids: Vec<String> = ids.map(|item| item.id.clone()).collect();
        ids.dedup();
        Row {
            verdict,
            name: item.line(),
            class: item.class,
            ids,
            baseline,
            target,
            reasons,
        }
    }

    // [impl:parity/fr-003#1]
    /// The test that shows that a removed behaviour is gone, or a reason if
    /// nobody can see that.
    fn absence(
        &self,
        item: &Compared,
        inspection: &Inspection,
        reasons: &mut Vec<String>,
    ) -> Option<Side> {
        let absence = item.absence.as_str();
        if absence.eq_ignore_ascii_case("not observable") {
            reasons.push("the decision says that the absence cannot be observed".to_string());
            return None;
        }
        if absence.is_empty() {
            let note =
                "the decision names no test for the absence, and does not say `not observable`";
            return Some(Side::unverified(note.to_string()));
        }
        let test = match absence.contains(':') {
            true => absence.to_string(),
            false => format!("test:{absence}"),
        };
        let test = match test.contains('#') {
            true => test,
            false => format!("{test}#*"),
        };
        Some(side(&[test], &self.settings.target, inspection))
    }
}

// [impl:parity/fr-004#1]
/// What the tests say in one environment. Only results count that are there
/// and up to date.
fn side(tests: &[String], projects: &[String], inspection: &Inspection) -> Side {
    if tests.is_empty() {
        return Side::unverified("the requirement needs no test".to_string());
    }
    let mut side = Side {
        state: SideState::Passed,
        tests: tests.to_vec(),
        notes: Vec::new(),
    };
    for test in tests {
        let tags = inspection.tags.iter().filter(|tag| fits(test, &tag.tag.id));
        let tags: Vec<&InspectedTag> = tags.collect();
        if tags.is_empty() {
            side.lacks(format!("no code has the tag {test}"));
        }
        for tag in tags {
            let id = &tag.tag.id;
            if tag.tests.is_empty() || tag.state == TestState::Outdated {
                let reason = tag
                    .reason
                    .as_ref()
                    .map_or(String::new(), |r| format!(", {r}"));
                side.lacks(format!("{id}: {}{reason}", tag.state.as_str()));
                continue;
            }
            // Such as a filtered run, which does not know all cases. A failure
            // still counts.
            if let Some(reason) = &tag.reason {
                side.lacks(format!("{id}: {reason}"));
            }
            // An error of the whole run, or a test that never ran, belongs to
            // no project, so it can concern each of them.
            let nowhere = tag.tests.iter().filter(|test| test.context.is_none());
            for test in nowhere.filter(|test| !test.passed()) {
                let state = TestState::of(std::slice::from_ref(test)).as_str();
                side.lacks(format!("{id}: {state} without a project, {}", test.name));
            }
            for project in projects {
                let there = tag.tests.iter();
                let there = there.filter(|test| test.context.as_ref() == Some(project));
                let there: Vec<TestReport> = there.cloned().collect();
                if there.is_empty() {
                    side.lacks(format!("{id}: no result in {project}"));
                    continue;
                }
                match TestState::of(&there) {
                    TestState::Passed => {}
                    TestState::Failed => side.fails(format!("{id}: failed in {project}")),
                    state => side.lacks(format!("{id}: {} in {project}", state.as_str())),
                }
            }
        }
    }
    side
}
