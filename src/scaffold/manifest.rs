//! What was installed, and whether a file may be updated.
//!
//! The manifest keeps the hash of every file as it was written. A file whose
//! content still matches is safe to update; any other was edited by the user.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::setup::Setup;
use crate::error::{Error, Result};
use crate::files::read_optional;

pub const MANIFEST: &str = ".specify/specknit.json";

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Manifest {
    /// The specknit version that wrote the files.
    pub version: String,
    pub agent: String,
    /// `None` if `init` never got one, which means everything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<Setup>,
    /// SHA-256 by path relative to the project root.
    pub files: BTreeMap<String, String>,
    /// SHA-256 of the block in `CLAUDE.md`, if `init` was asked to write it.
    /// The rest of that file belongs to the user.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claude_md: Option<String>,
}

impl Manifest {
    pub fn load(root: &Path) -> Result<Option<Self>> {
        let path = root.join(MANIFEST);
        match read_optional(&path)? {
            Some(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|error| Error::usage(format!("{MANIFEST}: {error}"))),
            None => Ok(None),
        }
    }

    /// Decide about the file `path`, by the hash of the text that is shipped
    /// and of the one that is there.
    pub fn decide(&self, path: &str, shipped: &str, found: Option<&str>, force: bool) -> Decision {
        // [impl:core/fr-013#1]
        let unedited = found.is_none() || self.files.get(path).map(String::as_str) == found;
        if found == Some(shipped) {
            Decision::Unchanged
        } else if unedited || force {
            Decision::Write
        } else {
            Decision::Keep
        }
    }
}

/// What `init` does with a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// It already has the shipped text.
    Unchanged,
    Write,
    /// The user edited it.
    Keep,
}

/// Ignores the line endings, which Git may rewrite on checkout.
pub fn hash(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    for (i, line) in bytes.split(|&b| b == b'\n').enumerate() {
        if i > 0 {
            hasher.update(b"\n");
        }
        hasher.update(line.strip_suffix(b"\r").unwrap_or(line));
    }
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_force_overwrites_what_the_user_wrote() {
        let mut manifest = Manifest::default();
        manifest.files.insert("known".into(), "old".into());
        for (path, found, force, decision) in [
            ("known", None, false, Decision::Write),
            ("known", Some("old"), false, Decision::Write),
            ("known", Some("new"), false, Decision::Unchanged),
            ("known", Some("edited"), false, Decision::Keep),
            ("known", Some("edited"), true, Decision::Write),
            ("unknown", None, false, Decision::Write),
            ("unknown", Some("old"), false, Decision::Keep),
            ("unknown", Some("new"), false, Decision::Unchanged),
        ] {
            let decided = manifest.decide(path, "new", found, force);
            assert_eq!(decided, decision, "{path} {found:?} {force}");
        }
    }
}
