//! Whether the results verify a requirement.

use std::path::Path;

use super::matching::{self, Selected};
use super::report::{TagReport, TestReport};
use crate::trace::TestTag;

// [impl:verify/fr-001#1]
/// `selected` is what the tag stands for, see [`matching::Sources::select`].
pub fn check_tag(
    tag: TestTag,
    root: &Path,
    selected: std::result::Result<&[Selected], String>,
) -> TagReport {
    let (tests, reason) = match selected {
        Ok(selected) => {
            let tests = matching::results(selected, root);
            let nothing = tests.is_empty();
            let nothing = nothing.then(|| "there is no test at the tag".into());
            let reason = nothing.or_else(|| matching::unproven(selected));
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
