//! Whether the results verify a requirement.

use std::path::Path;

use super::matching;
use super::report::{TagReport, TestReport};
use super::source::Source;
use crate::project::Project;
use crate::trace::TestTag;

// [impl:verify/fr-001#1]
pub fn check_tag(tag: TestTag, project: &Project, cwd: &Path, sources: &[Source]) -> TagReport {
    let file = cwd.join(&tag.file);
    let (tests, reason) = match matching::select(&file, tag.line, sources) {
        Ok(selected) => {
            let tests = matching::results(&selected, project);
            let reason = tests
                .is_empty()
                .then(|| "there is no test at the tag".into());
            (tests, reason)
        }
        Err(reason) => (Vec::new(), Some(reason)),
    };
    TagReport {
        verified: reason.is_none() && tests.iter().all(TestReport::passed),
        tag,
        tests,
        reason,
        ownership: None,
    }
}
