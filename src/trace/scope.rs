//! Which items and files belong to one feature.

use std::path::Path;

use flashtrace::paths::display_relative;
use flashtrace::report_json::ReportDocument;

use crate::error::{Error, Result};
use crate::project::Project;
use crate::project::features::FeatureGroup;

/// What belongs to one feature: its ID group and its directory.
#[derive(Debug)]
pub struct Scope {
    pub group: String,
    /// `<dir>/` prefixes as the report spells them; empty for a group that
    /// exists in IDs only.
    pub dirs: Vec<String>,
    pub other_dirs: Vec<String>,
}

impl Scope {
    pub fn resolve(
        project: &Project,
        cwd: &Path,
        feature: &str,
        document: &ReportDocument,
    ) -> Result<Scope> {
        let ids = document.items.iter().map(|item| item.id.as_str());
        let (group, features) = group_named(project, feature, ids)?;
        let is_own = |f: &FeatureGroup| f.group.as_ref() == Ok(&group);
        let prefix = |f: &FeatureGroup| {
            if f.dir == cwd {
                // files below the working directory are shown without a prefix
                String::new()
            } else {
                display_relative(cwd, &f.dir.to_string_lossy()).replace('\\', "/") + "/"
            }
        };
        let (own, other): (Vec<_>, Vec<_>) = features.iter().partition(|f| is_own(f));
        Ok(Scope {
            dirs: own.into_iter().map(prefix).collect(),
            other_dirs: other.into_iter().map(prefix).collect(),
            group,
        })
    }

    pub fn owns_file(&self, file: &str) -> bool {
        contains(&self.dirs, file)
    }

    pub fn owns_id(&self, id: &str) -> bool {
        in_group(id, &self.group)
    }
}

/// The ID group of a feature that is named by its group, directory name or path,
/// and all features of the project. `ids` are those in use.
pub fn group_named<'a>(
    project: &Project,
    feature: &str,
    mut ids: impl Iterator<Item = &'a str>,
) -> Result<(String, Vec<FeatureGroup>)> {
    let name = feature.trim_end_matches(['/', '\\']);
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let features = project.features()?;
    let dir_name = |f: &FeatureGroup| {
        let name = f.dir.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    };
    let group = match features.iter().find(|f| dir_name(f) == name) {
        Some(feature) => feature
            .group
            .clone()
            .map_err(|error| Error::usage(error.to_string()))?,
        None => name.to_string(),
    };
    let is_own = |f: &FeatureGroup| f.group.as_ref() == Ok(&group);
    let known = features.iter().any(is_own) || ids.any(|id| in_group(id, &group));
    if group.is_empty() || !known {
        let names: Vec<String> = features.iter().map(dir_name).collect();
        return Err(Error::usage(if names.is_empty() {
            format!("unknown feature \"{feature}\"; specs/ has no features")
        } else {
            format!(
                "unknown feature \"{feature}\" (known: {})",
                names.join(", ")
            )
        }));
    }
    Ok((group, features))
}

/// Whether one of the directory prefixes holds `file`. An empty prefix is the
/// working directory, which holds everything not reached through `..`.
pub fn contains(prefixes: &[String], file: &str) -> bool {
    prefixes.iter().any(|prefix| {
        if prefix.is_empty() {
            !file.starts_with("../")
        } else {
            file.starts_with(prefix)
        }
    })
}

/// `req:login/fr-001#1` is in `login`, and so is `req:login/session/a#1`.
pub fn in_group(id: &str, group: &str) -> bool {
    id.split_once(':')
        .and_then(|(_, path)| path.strip_prefix(group))
        .is_some_and(|rest| rest.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_owns_its_ids_and_nested_ones_only() {
        assert!(in_group("req:login/fr-001#1", "login"));
        assert!(in_group("impl:login/session/a#1", "login"));
        assert!(!in_group("req:login-page/fr-001#1", "login"));
        assert!(!in_group("req:login#1", "login"));
        assert!(!in_group("req:auth/login/a#1", "login"));
    }
}
