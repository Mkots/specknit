//! Whether the results verify a requirement.

use std::path::Path;

use super::matching;
use super::projects::Exceptions;
use super::report::{TagReport, TestReport};
use super::source::Source;
use crate::trace::TestTag;

// [impl:verify/fr-001#1]
pub fn check_tag(
    tag: TestTag,
    root: &Path,
    cwd: &Path,
    sources: &[Source],
    exceptions: &Exceptions,
) -> TagReport {
    let file = cwd.join(&tag.file);
    let mut not_applicable = Vec::new();
    let (tests, reason) = match matching::select(&file, tag.line, sources) {
        Ok(selected) => {
            let results = matching::results(&selected, root, &tag, exceptions);
            let tests = results.tests;
            not_applicable = results.not_applicable;
            let nothing = tests.is_empty();
            let nothing = nothing.then(|| "there is no test at the tag".into());
            let reason = nothing
                .or_else(|| matching::unproven(&selected))
                .or_else(|| matching::untold(&selected));
            (tests, reason)
        }
        Err(reason) => (Vec::new(), Some(reason)),
    };
    TagReport {
        verified: reason.is_none() && tests.iter().all(TestReport::passed),
        tag,
        tests,
        reason,
        not_applicable,
        ownership: None,
    }
}
