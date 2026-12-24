//! The file of a baseline: the reviewed documents of all features.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tempfile::TempDir;

use crate::error::{Error, Result};
use crate::files;
use crate::output::to_json;
use crate::project::Project;
use crate::scaffold::manifest;

pub const DIR: &str = ".specify/baselines";
const VERSION: u32 = 1;

// [impl:baseline/fr-001#1]
/// Text in JSON, because flashtrace reads Markdown everywhere and would find
/// each requirement twice.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    version: u32,
    pub name: String,
    pub created: String,
    /// The commit that was checked out, for people. Nothing depends on it.
    pub commit: Option<String>,
    checksum: String,
    /// By path from the root of the project.
    pub documents: BTreeMap<String, String>,
}

/// The project as it was, in a temporary directory that is removed when
/// dropped.
#[derive(Debug)]
pub struct Restored {
    pub project: Project,
    _dir: TempDir,
}

/// `.specify/baselines/<name>.json`
pub fn file(name: &str) -> String {
    format!("{DIR}/{name}.json")
}

pub fn check_name(name: &str) -> Result<()> {
    let is_plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    if name.is_empty() || name.starts_with('-') || !name.chars().all(is_plain) {
        return Err(Error::usage(format!(
            "\"{name}\" is no name for a baseline; use lower-case letters, digits and '-'"
        )));
    }
    Ok(())
}

fn checksum(documents: &BTreeMap<String, String>) -> Result<String> {
    Ok(manifest::hash(to_json(documents)?.as_bytes()))
}

impl Snapshot {
    pub fn new(
        name: &str,
        commit: Option<String>,
        documents: BTreeMap<String, String>,
    ) -> Result<Self> {
        Ok(Self {
            version: VERSION,
            name: name.to_string(),
            created: jiff::Timestamp::now().to_string(),
            commit,
            checksum: checksum(&documents)?,
            documents,
        })
    }

    // [impl:baseline/fr-003#1]
    /// Write the file, unless there is one.
    pub fn create(&self, project: &Project) -> Result<()> {
        let file = file(&self.name);
        let text = to_json(self)? + "\n";
        if files::create(project.root(), &project.root().join(&file), &text)? {
            return Ok(());
        }
        Err(Error::usage(format!(
            "{file} exists, and a baseline is never replaced; choose another name"
        )))
    }

    pub fn load(project: &Project, name: &str) -> Result<Self> {
        check_name(name)?;
        let file = file(name);
        let Some(text) = files::read_text_optional(&project.root().join(&file))? else {
            let names = names(project)?.join(", ");
            return Err(Error::usage(match names.as_str() {
                "" => format!(
                    "there is no baseline {name}; create it with `specknit baseline create {name}`"
                ),
                names => format!("there is no baseline {name}; there are: {names}"),
            }));
        };
        let refused = |reason: String| Error::usage(format!("{file} cannot be used: {reason}"));
        let snapshot: Self =
            serde_json::from_str(&text).map_err(|error| refused(error.to_string()))?;
        if snapshot.version != VERSION {
            let version = snapshot.version;
            return Err(refused(format!("it has the unknown version {version}")));
        }
        if snapshot.checksum != checksum(&snapshot.documents)? {
            return Err(refused(
                "its content was changed after it was created; restore the file".to_string(),
            ));
        }
        Ok(snapshot)
    }

    pub fn restore(&self) -> Result<Restored> {
        restore(&self.documents)
    }
}

/// The documents as a project of their own.
pub fn restore(documents: &BTreeMap<String, String>) -> Result<Restored> {
    let dir = tempfile::Builder::new()
        .prefix("specknit-documents-")
        .tempdir()
        .map_err(Error::io("create a directory in", &std::env::temp_dir()))?;
    // A name that starts with a dot, or ignore files above it, hide nothing.
    for (path, text) in documents {
        files::create(dir.path(), &dir.path().join(path), text)?;
    }
    Ok(Restored {
        project: Project::at(dir.path()),
        _dir: dir,
    })
}

/// The baselines of a project, sorted by name.
pub fn names(project: &Project) -> Result<Vec<String>> {
    let dir: PathBuf = project.root().join(DIR);
    let entries = match std::fs::read_dir(&dir) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries.map_err(Error::io("read", &dir))?,
    };
    let mut names = Vec::new();
    for entry in entries {
        let name = entry.map_err(Error::io("read", &dir))?.file_name();
        if let Some(name) = name.to_string_lossy().strip_suffix(".json") {
            names.push(name.to_string());
        }
    }
    names.sort();
    Ok(names)
}
