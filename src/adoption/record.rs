//! `.specify/adoption.json`: what was not covered when the project started with
//! specknit, or when somebody last recorded it.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::Mode;
use crate::error::{Error, Result};
use crate::files;
use crate::init::hash;
use crate::output::to_json;
use crate::policy::Exempt;
use crate::project::Project;
use crate::snapshot::Snapshot;
use crate::untraced::{self, Kind, UntracedReport};

pub const RECORD: &str = ".specify/adoption.json";
const VERSION: u32 = 1;

/// Sorted, so that a change of it is easy to review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub version: u32,
    /// Files that lead to no requirement, with the hash of their text.
    pub files: BTreeMap<String, String>,
    /// What the policy misses, by the ID with its revision.
    pub requirements: BTreeMap<String, BTreeSet<Exempt>>,
}

impl Default for Record {
    fn default() -> Self {
        Self {
            version: VERSION,
            files: BTreeMap::new(),
            requirements: BTreeMap::new(),
        }
    }
}

impl Record {
    pub fn load(project: &Project) -> Result<Option<Self>> {
        let text = files::read_optional(&project.root().join(RECORD))?;
        text.map(|text| Self::parse(&text)).transpose()
    }

    pub fn parse(text: &[u8]) -> Result<Self> {
        let refused = |message: String| Error::usage(format!("{RECORD}: {message}"));
        let record: Self =
            serde_json::from_slice(text).map_err(|error| refused(error.to_string()))?;
        if record.version != VERSION {
            let version = record.version;
            return Err(refused(format!(
                "version {version} is not supported, this specknit reads {VERSION}"
            )));
        }
        Ok(record)
    }

    pub fn write(&self, project: &Project) -> Result<()> {
        let text = format!("{}\n", to_json(self)?);
        files::replace(project.root(), &project.root().join(RECORD), text)
    }

    /// How many checks of requirements it has.
    pub fn checks(&self) -> usize {
        self.requirements.values().map(BTreeSet::len).sum()
    }
}

/// A file that needs a requirement, because the record does not excuse it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unrecorded {
    pub file: String,
    /// It is recorded with another text.
    pub changed: bool,
    /// The tags that it has, none of which fits.
    pub tags: Vec<String>,
}

/// The files of the working tree next to the record.
#[derive(Debug)]
pub struct Files {
    pub inspected: usize,
    pub linked: usize,
    /// Those without a requirement, with the hash of their text.
    pub gaps: BTreeMap<String, String>,
    pub unrecorded: Vec<Unrecorded>,
    /// Recorded ones that lead to a requirement now, or are gone.
    pub closed: Vec<String>,
}

impl Files {
    // [impl:adoption/fr-002#1]
    pub fn compare(snapshot: &Snapshot, record: &Record, mode: Mode) -> Result<Self> {
        let report = untraced::untraced(
            snapshot,
            snapshot.project.root(),
            &untraced::Options::default(),
        )?;
        let UntracedReport {
            inspected,
            linked,
            gaps: untraced,
            ..
        } = report;
        let mut gaps = BTreeMap::new();
        let mut unrecorded = Vec::new();
        for gap in untraced {
            let path = snapshot.project.root().join(&gap.file);
            let text = std::fs::read(&path).map_err(Error::io("read", &path))?;
            let now = hash(&text);
            let known = record.files.get(&gap.file);
            let is_excused = known.is_some_and(|known| mode == Mode::New || *known == now);
            if !is_excused {
                let tags = match gap.kind {
                    Kind::Untagged => Vec::new(),
                    Kind::Unlinked => gap.tags.into_iter().map(|tag| tag.id).collect(),
                };
                unrecorded.push(Unrecorded {
                    file: gap.file.clone(),
                    changed: known.is_some(),
                    tags,
                });
            }
            gaps.insert(gap.file, now);
        }
        let closed = record.files.keys();
        let closed = closed.filter(|file| !gaps.contains_key(*file));
        Ok(Self {
            inspected,
            linked,
            closed: closed.cloned().collect(),
            gaps,
            unrecorded,
        })
    }
}

impl Unrecorded {
    pub fn message(&self) -> String {
        let reason = match self.changed {
            true => "it changed since it was recorded",
            false => "it is no recorded gap",
        };
        format!("no requirement leads to this file, and {reason}")
    }
}
