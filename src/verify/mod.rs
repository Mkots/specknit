//! `specknit verify`: the trace, backed by the results of a test run.
//!
//! flashtrace proves that a test exists for a requirement. This command adds
//! that the test passed. It reads the report of a run and starts none itself.
//!
//! `source` loads the reports, `freshness` refuses outdated ones,
//! `matching` finds the results behind a tag, `evaluation` decides about
//! it, and `report` holds the verdict.

mod evaluation;
mod freshness;
mod matching;
mod report;
mod source;

use std::path::Path;

use crate::error::Result;
use crate::project::Project;
use crate::runners::Registry;
use crate::trace;
use evaluation::check_tag;
use freshness::refuse_outdated;
use source::Source;

pub use report::{SourceReport, Summary, TagReport, TestReport, VerifyReport};
pub use source::Input;

/// Check the project against the results that `inputs` name.
pub fn verify(
    project: &Project,
    cwd: &Path,
    runners: &Registry,
    inputs: &[Input],
) -> Result<VerifyReport> {
    let evidence = trace::evidence(project, cwd)?;
    let sources = inputs
        .iter()
        .map(|input| Source::load(project, runners, input))
        .collect::<Result<Vec<_>>>()?;
    refuse_outdated(project, &sources, &evidence.files)?;

    let tags = evidence
        .test_tags
        .into_iter()
        .map(|tag| check_tag(tag, project, cwd, &sources))
        .collect();
    Ok(VerifyReport::new(&sources, tags, evidence.defects))
}
