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
//! linked to their requirements. `shared` keeps what is needed several times.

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
mod shared;
mod source;

use std::path::Path;

use crate::error::Result;
use crate::project::Project;
use crate::runners::{Registry, real};
use crate::trace;
use evaluation::check_tag;
use freshness::refuse_outdated;
use projects::Exceptions;
use source::Source;

pub use declarations::Declarations;
pub use inspection::{InspectedReport, InspectedTag, Inspection, ReportState, TestState, inspect};
pub use projects::{Coverage, FeatureProjects, NotApplicable};
pub use report::{Attempt, SourceReport, Summary, TagReport, TestCounts, TestReport, VerifyReport};
pub use retries::{Flakiness, Retries, RetryPolicy};
pub use shared::Shared;
pub use source::Input;

/// Check the project against the results that `inputs` name.
///
/// A requirement without a passed test is a finding of the report. An error
/// means that there is no verdict: a runner is unknown or `runners` is empty,
/// results are missing, unreadable or older than the code, or the age of a
/// file cannot be determined.
pub fn verify(
    project: &Project,
    cwd: &Path,
    runners: &Registry,
    inputs: &[Input],
) -> Result<VerifyReport> {
    let evidence = trace::evidence(project, cwd)?;
    let exceptions = Exceptions::load(project, inputs)?;
    let sources = inputs
        .iter()
        .map(|input| Source::load(project, runners, input, None))
        .collect::<Result<Vec<_>>>()?;
    let sources: Vec<Source> = sources.into_iter().flatten().collect();
    let with_origin = sources.iter().filter(|source| source.run.origin.is_some());
    reports::one_run(with_origin.map(|source| (source.results.as_path(), &source.run)))?;
    let ages = refuse_outdated(project, &sources, &evidence.files)?;

    let root = real(project.root());
    let tags = evidence
        .test_tags
        .into_iter()
        .map(|tag| check_tag(tag, &root, cwd, &sources, &exceptions))
        .collect();
    Ok(VerifyReport::new(&sources, ages, tags, evidence.defects))
}
