//! Whether the results verify a requirement.

use std::path::Path;

use super::matching;
use super::report::{TagReport, TestReport};
use super::source::Source;
use crate::trace::TestTag;

// [impl:verify/fr-001#1]
pub fn check_tag(tag: TestTag, root: &Path, cwd: &Path, sources: &[Source]) -> TagReport {
    let file = cwd.join(&tag.file);
    let (tests, reason) = match matching::select(&file, tag.line, sources) {
        Ok(selected) => {
            let tests = matching::results(&selected, root);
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
        ownership: None,
    }
}
