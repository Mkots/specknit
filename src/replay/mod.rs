//! `specknit replay`: what the tests of the base say about the code of today.
//!
//! Where code and its test changed together, nobody can tell from the source
//! whether the behaviour changed. The old test can, if it runs on the new code.
//! This starts nothing: `plan` says what somebody has to run, `runs` reads the
//! reports and refuses those of other files, and `answer` says what they mean.
//! The answer changes no verdict.

mod answer;
mod plan;
mod runs;

use std::path::Path;

use crate::affected;
use crate::error::{Error, Result};
use crate::git::{self, Comparison};
use crate::review::Compared;
use crate::snapshot::Snapshot;

use answer::Evaluation;
use plan::Plan;
use runs::{Combination, Runs};

/// Raised when something in the JSON changes its meaning or goes away.
const VERSION: u32 = 1;

/// What to run for the changes since the merge base with `base`.
pub fn plan(snapshot: &Snapshot, base: &str) -> Result<Plan> {
    refuse_uncommitted(snapshot, None)?;
    Plan::new(snapshot, &compared(snapshot, base)?)
}

/// What the reports in `results` mean. The plan is made again, so that nobody
/// has to trust one that came with them.
pub fn evaluate(snapshot: &Snapshot, base: &str, results: &Path) -> Result<Evaluation> {
    refuse_uncommitted(snapshot, Some(results))?;
    let compared = compared(snapshot, base)?;
    let plan = Plan::new(snapshot, &compared)?;
    if plan.pairs.is_empty() {
        return Ok(Evaluation::new(plan, Vec::new()));
    }
    let before = &compared.before;
    let load = |combination| {
        let tests = match combination {
            Combination::NewNew => snapshot,
            Combination::OldOld | Combination::OldNew => before,
        };
        Runs::load(tests, combination, results, &plan)
    };
    let runs = [
        load(Combination::OldOld)?,
        load(Combination::NewNew)?,
        load(Combination::OldNew)?,
    ];
    let answers = plan.pairs.iter().map(|pair| answer::answer(pair, &runs));
    let answers = answers.collect();
    Ok(Evaluation::new(plan, answers))
}

fn compared(snapshot: &Snapshot, base: &str) -> Result<Compared> {
    affected::compare(snapshot, Comparison::new(&snapshot.project, base)?)
}

// [impl:replay/fr-001#1]
/// Checkouts have what is in a commit, so a plan for anything else would be
/// about other code than the runs.
fn refuse_uncommitted(snapshot: &Snapshot, results: Option<&Path>) -> Result<()> {
    let project = &snapshot.project;
    let results = results.map(|dir| project.relative(dir));
    let is_result = |file: &str| {
        let results = results.as_deref();
        results.is_some_and(|dir| Path::new(file).starts_with(dir))
    };
    let changed = git::working_tree(project)?.files;
    match changed.keys().find(|file| !is_result(file)) {
        Some(file) => Err(Error::usage(format!(
            "{file} has changes that are in no commit, and a checkout for the tests would not have \
             them; commit or remove them"
        ))),
        None => Ok(()),
    }
}
