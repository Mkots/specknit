//! `specknit verify`: the trace, backed by the results of a test run.
//!
//! flashtrace proves that a test exists for a requirement. This command adds
//! that the test passed. It reads the report of a run and starts none itself.
//!
//! `source` loads the reports, `reports` joins those that belong together, `freshness` refuses outdated ones
//! with the content in `fingerprint`,
//! `matching` finds the results behind a tag, `projects` knows where it has to have some, `evaluation` decides about
//! it, `retries` counts the flaky ones, and `report` holds the verdict. `inspection` looks at the same results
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
mod report;
pub(crate) mod reports;
pub mod retries;
mod source;

use std::path::Path;

use crate::error::Result;
use crate::runners::real;
use crate::snapshot::Snapshot;
use crate::trace::TestTag;
use evaluation::check_tag;
use freshness::refuse_outdated;
use matching::Sources;
use projects::Exceptions;
use source::Source;

pub use declarations::Declarations;
pub use inspection::{InspectedReport, InspectedTag, Inspection, ReportState, TestState};
pub use projects::{Coverage, FeatureProjects, NotApplicable};
pub use report::{Attempt, SourceReport, Summary, TagReport, TestCounts, TestReport, VerifyReport};
pub(crate) use reports::Reports;
pub use retries::{Flakiness, Retries, RetryPolicy};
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
    let with_origin = sources.iter().filter(|source| source.run.origin.is_some());
    reports::one_run(with_origin.map(|source| (source.results.as_path(), &*source.run)))?;
    let ages = refuse_outdated(project, &sources, &evidence.files)?;

    let root = real(project.root());
    let index = Sources::new(&sources);
    let mut tags: Vec<TestTag> = evidence
        .test_tags
        .iter()
        .map(|tag| tag.seen_from(cwd, project))
        .collect();
    // The order of the paths that the report shows, as in the trace.
    tags.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    let tags = tags.into_iter().map(|tag| {
        let selected = index.select(&cwd.join(&tag.file), tag.line);
        check_tag(
            tag,
            &root,
            selected.as_deref().map_err(Clone::clone),
            &exceptions,
        )
    });
    let tags = tags.collect();
    Ok(VerifyReport::new(&sources, ages, tags, evidence.defects))
}
