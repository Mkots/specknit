//! ID model: feature directory names, ID groups and requirement IDs.
//!
//! `specs/001-login/` gives the group `login`; `FR-001` in it is
//! `req:login/fr-001#1`.

use crate::error::{Error, Result};
use crate::project::Project;

/// A feature directory and the ID group it owns.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct FeatureGroup {
    /// Directory name under `specs/`, e.g. `001-login`.
    pub dir_name: String,
    /// ID group, e.g. `login`.
    pub group: String,
}

/// Short name for a free-text description or `--short-name`: lowercase ASCII
/// words joined by `-`, e.g. `Add user login` → `user-login`.
pub fn slugify(_text: &str) -> Result<String> {
    Err(Error::NotImplemented("ident::slugify"))
}

/// The ID group of a feature directory name: numeric or timestamp prefix
/// removed, `f-` put in front when the rest starts with a digit
/// (`003-2fa` → `f-2fa`).
pub fn group_of(_dir_name: &str) -> Result<String> {
    Err(Error::NotImplemented("ident::group_of"))
}

/// Every feature directory with its group, sorted by directory name.
/// Collisions are kept, so `lint` can report them.
pub fn feature_groups(_project: &Project) -> Result<Vec<FeatureGroup>> {
    Err(Error::NotImplemented("ident::feature_groups"))
}

/// An error when an existing feature already owns `group`.
pub fn ensure_group_is_free(_project: &Project, _group: &str) -> Result<()> {
    Err(Error::NotImplemented("ident::ensure_group_is_free"))
}
