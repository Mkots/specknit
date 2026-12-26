//! Which feature is active, and the lock around changing it.
//!
//! [`active`] and [`active_dir`] only read. [`lock`] and [`set_active`] write
//! below `.specify/`.

use std::env::VarError;
use std::fs::File;
use std::path::PathBuf;

use crate::error::{Error, Result};
use crate::files::{self, normalize};
use crate::project::Project;
use crate::project::features::FeatureGroup;

/// Overrides the active feature, as in Spec Kit.
const FEATURE_ENV: &str = "SPECIFY_FEATURE_DIRECTORY";

// [impl:core/fr-020#1]
/// Waits for other commands in this project that take a number, `feature new`
/// and `adr new`. Released on drop; the
/// empty file stays, since removing it would let two callers lock two files.
pub fn lock(project: &Project) -> Result<File> {
    let path = files::target(project.root(), &project.specify_dir().join("feature.lock"))?;
    #[expect(
        clippy::disallowed_methods,
        reason = "`files::target` checked the path"
    )]
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(Error::io("open", &path))?;
    file.lock().map_err(Error::io("lock", &path))?;
    Ok(file)
}

#[derive(serde::Deserialize)]
struct FeatureJson {
    feature_directory: Option<String>,
}

// [impl:core/fr-030#1]
/// The active feature's directory, if one is set: `specs/<name>` in this
/// project, anything else is refused. It need not exist.
pub fn active(project: &Project) -> Result<Option<PathBuf>> {
    let from_env = match std::env::var(FEATURE_ENV) {
        Ok(value) => Some(value).filter(|value| !value.is_empty()),
        Err(VarError::NotPresent) => None,
        Err(VarError::NotUnicode(_)) => {
            return Err(Error::usage(format!("{FEATURE_ENV} is not valid UTF-8")));
        }
    };
    let value =
        match from_env {
            Some(value) => Some(value),
            None => {
                let path = project.feature_json();
                match files::read_text_optional(&path)? {
                    Some(text) => serde_json::from_str::<FeatureJson>(&text)
                        .map_err(|error| {
                            Error::usage(format!(
                                "{}: {error}; expected {{\"feature_directory\": \"specs/<name>\"}}",
                                path.display()
                            ))
                        })?
                        .feature_directory,
                    None => None,
                }
            }
        };
    value
        .filter(|value| !value.is_empty())
        .map(|value| feature_dir(project, &value))
        .transpose()
}

// [impl:core/fr-023#1]
/// Resolves a configured feature directory, absolute or relative to the
/// project root, to `specs/<name>`. Links are followed first, so none can lead
/// out of `specs/`.
fn feature_dir(project: &Project, value: &str) -> Result<PathBuf> {
    let specs = project.specs_dir();
    // `join` keeps an absolute path as it is
    let dir = project.root().join(value);
    let (real_dir, real_specs) = match (dir.canonicalize(), specs.canonicalize()) {
        (Ok(dir), Ok(specs)) => (dir, specs),
        _ => (normalize(&dir), normalize(&specs)),
    };
    match real_dir.file_name() {
        Some(name) if real_dir.parent() == Some(&real_specs) => Ok(specs.join(name)),
        _ => Err(Error::usage(format!(
            "the active feature {value} is not a directory in specs/ of this project; \
             correct .specify/feature.json or {FEATURE_ENV}"
        ))),
    }
}

pub fn active_dir(project: &Project) -> Result<PathBuf> {
    let dir = active(project)?
        .ok_or_else(|| Error::usage("no active feature; run /specknit-specify first"))?;
    if !dir.is_dir() {
        return Err(Error::usage(format!(
            "the active feature {} does not exist; run /specknit-specify first",
            project.relative(&dir)
        )));
    }
    Ok(dir)
}

// [impl:context/fr-001#1]
/// The directory of the feature that the user named by ID group, directory
/// name or path, or else the active one. Nothing becomes active by this.
pub fn select(project: &Project, feature: Option<&str>) -> Result<PathBuf> {
    let Some(feature) = feature else {
        return active_dir(project);
    };
    let features = project.features()?;
    let name = |feature: &FeatureGroup| {
        let name = feature.dir.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    };
    let wanted = feature.trim_end_matches(['/', '\\']);
    let wanted = wanted.rsplit(['/', '\\']).next().unwrap_or(wanted);
    let by_name = features.iter().find(|feature| name(feature) == wanted);
    if let Some(found) = by_name {
        return Ok(found.dir.clone());
    }
    let mut by_group = features
        .iter()
        .filter(|feature| feature.group.as_deref() == Ok(wanted));
    match (by_group.next(), by_group.next()) {
        (Some(found), None) => Ok(found.dir.clone()),
        (Some(first), Some(second)) => Err(Error::usage(format!(
            "{} and {} share the group \"{wanted}\"; name the directory",
            name(first),
            name(second)
        ))),
        (None, _) if features.is_empty() => Err(Error::usage(format!(
            "unknown feature \"{feature}\"; specs/ has no features"
        ))),
        (None, _) => Err(Error::usage(format!(
            "unknown feature \"{feature}\" (known: {})",
            features.iter().map(name).collect::<Vec<_>>().join(", ")
        ))),
    }
}

pub fn set_active(project: &Project, feature: &str) -> Result<()> {
    let json = serde_json::json!({ "feature_directory": format!("specs/{feature}") });
    files::replace(project.root(), &project.feature_json(), format!("{json}\n")).map_err(|error| {
        error.within(format_args!(
            "specs/{feature} was created, but could not be made the active feature"
        ))
    })
}
