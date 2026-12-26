//! `specknit verify`: the trace, backed by the results of a test run.
//!
//! flashtrace proves that a test exists for a requirement. This command adds
//! that the test passed. It reads the report of a run and starts none itself.
//!
//! `source` loads the reports, `reports` joins those that belong together, `freshness` refuses outdated ones
//! with the content in `fingerprint`,
//! `matching` finds the results behind a tag, `projects` knows where it has to have some, `evaluation` decides about
//! it, `retries` counts the flaky ones, and `report` holds the verdict. `relying` knows
//! which of them are outdated by something that only one test relies on. `inspection` looks at the same results
//! without a verdict, and `declarations` at the source of the tests. `execution` adds whether the tests ran the code that is
//! linked to their requirements.

mod declarations;
mod evaluation;
pub mod execution;
pub(crate) mod fingerprint;
mod freshness;
mod inspection;
mod matching;
pub mod projects;
mod relying;
mod report;
pub(crate) mod reports;
pub mod retries;
mod source;

use std::collections::BTreeSet;
use std::path::Path;

use crate::error::Result;
use crate::runners::real;
use crate::snapshot::Snapshot;
use crate::trace::TestTag;
use evaluation::check_tag;
use freshness::refuse_outdated;
use matching::Sources;
use projects::Exceptions;
use relying::{Relying, Run};
use source::Source;

pub use declarations::Declarations;
pub use inspection::{InspectedReport, InspectedTag, Inspection, ReportState, TestState};
pub use projects::{Coverage, FeatureProjects};
pub use report::{Attempt, TagReport, TestCounts, TestReport, VerifyReport};
pub(crate) use reports::Reports;
pub use retries::{Retries, RetryPolicy};
pub use source::Input;

/// Check the project against the results that a snapshot has.
///
/// A requirement without a passed test is a finding of the report. An error
/// means that there is no verdict: a runner is unknown or `runners` is empty,
/// results are missing, unreadable or older than the code, or the age of a
/// file cannot be determined.
pub fn verify(snapshot: &Snapshot, cwd: &Path) -> Result<VerifyReport> {
    let evidence = snapshot.evidence()?;
    let (project, inputs) = (&snapshot.project, &snapshot.inputs);
    let exceptions = Exceptions::load(project, inputs)?;
    let sources = inputs
        .iter()
        .map(|input| Source::load(snapshot, input))
        .collect::<Result<Vec<_>>>()?;
    let sources: Vec<Source> = sources.into_iter().flatten().collect();
    reports::belong_together(&sources)?;
    let (ages, mut rans) = refuse_outdated(project, &sources, &evidence.files)?;

    let root = real(project.root());
    let index = Sources::new(&sources);
    let tags = evidence.test_tags.iter().map(|tag| {
        let selected = index.select(&project.root().join(&tag.file), tag.line);
        let about = selected.iter().flatten();
        let results = about.map(|(source, _)| project.relative(&source.results));
        let results: BTreeSet<String> = results.collect();
        let report = check_tag(
            tag.seen_from(cwd, project),
            &root,
            selected.as_deref().map_err(Clone::clone),
            &exceptions,
        );
        (tag, results, report)
    });
    let mut tags: Vec<(&TestTag, BTreeSet<String>, TagReport)> = tags.collect();
    let relying = Relying::of(snapshot, evidence.test_tags.iter())?;
    let runs = sources.iter().zip(&mut rans);
    let runs = runs.map(|(source, ran)| Run {
        results: project.relative(&source.results),
        ran,
    });
    let mut runs: Vec<Run> = runs.collect();
    let passed = tags
        .iter()
        .filter(|(.., report)| TestState::of(&report.tests) == TestState::Passed);
    let passed = passed.map(|(tag, results, _)| (*tag, results));
    let outdated = relying.outdated(project, &mut runs, passed)?;
    for (tag, _, report) in &mut tags {
        report.unknown_inputs = relying.doubts(tag);
        if let Some(reason) = outdated.reason(tag) {
            report.verified = false;
            report.reason = Some(format!("outdated: {reason}"));
        }
    }
    let mut tags: Vec<TagReport> = tags.into_iter().map(|(.., report)| report).collect();
    // The order of the paths that the report shows, as in the trace.
    tags.sort_by(|a, b| (&a.tag.file, a.tag.line).cmp(&(&b.tag.file, b.tag.line)));
    Ok(VerifyReport::new(&sources, ages, tags, evidence.defects))
}
