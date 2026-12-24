//! What `specknit init` would change, line by line.

use serde::Serialize;
use similar::TextDiff;

/// The installed text of a file held against the one that specknit has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileDiff {
    pub path: String,
    /// In the unified format.
    pub diff: String,
}

impl FileDiff {
    // [impl:upgrade-preview/fr-002#1]
    /// Line endings do not count, as everywhere in `init`.
    pub fn new(path: &str, installed: &[u8], bundled: &[u8]) -> Self {
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).replace("\r\n", "\n");
        let diff = TextDiff::from_lines(text(installed), text(bundled))
            .unified_diff()
            .header(&format!("installed/{path}"), &format!("bundled/{path}"))
            .to_string();
        Self {
            path: path.to_string(),
            diff: diff.trim_end().to_string(),
        }
    }
}
