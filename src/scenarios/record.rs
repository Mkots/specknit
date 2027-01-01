//! `reviews.json`: the reviews of a feature.

use serde::{Deserialize, Serialize};

use super::snapshot::Snapshot;
use crate::documents::Row;
use crate::error::{Error, Result};
use crate::files;
use crate::output;
use crate::project::Project;

/// Version 1 does not say what the tests rely on. Version 2 can have whole
/// files where version 3 has items of them, and both are compared.
const VERSION: u32 = 3;
const OLDEST: u32 = 1;

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Records {
    version: u32,
    pub reviews: Vec<Snapshot>,
}

/// Read first, because another version can have other fields.
#[derive(Deserialize)]
struct Header {
    version: u32,
}

// [impl:scenario-review/fr-009#2]
impl Records {
    /// `file` starts at the root of the project. `None` if it does not exist.
    pub fn load(project: &Project, file: &str) -> Result<Option<Self>> {
        let Some(text) = files::read_text_optional(&project.root().join(file))? else {
            return Ok(None);
        };
        let refused = |error: serde_json::Error| Error::usage(format!("{file}: {error}"));
        let Header { version } = serde_json::from_str(&text).map_err(refused)?;
        if !(OLDEST..=VERSION).contains(&version) {
            return Err(Error::usage(format!(
                "{file} has version {version}, and this specknit only knows the versions {OLDEST} to {VERSION}"
            )));
        }
        let records: Self = serde_json::from_str(&text).map_err(refused)?;
        for (at, review) in records.reviews.iter().enumerate() {
            let key = key(review);
            if records.reviews[..at]
                .iter()
                .any(|other| self::key(other) == key)
            {
                return Err(Error::usage(format!(
                    "{file} has two reviews of \"{}\"",
                    review.scenario
                )));
            }
        }
        Ok(Some(records))
    }

    pub fn save(&mut self, project: &Project, file: &str) -> Result<()> {
        self.version = VERSION;
        // A review changes as few lines as possible, whatever the order of the
        // table is.
        self.reviews
            .sort_by(|a, b| (&a.scenario, &a.id).cmp(&(&b.scenario, &b.id)));
        let text = output::to_json(self)? + "\n";
        files::replace(project.root(), &project.root().join(file), &text)
    }

    /// The review of a row. One that was made before the row got its ID is
    /// found by the name.
    pub fn of(&self, row: &Row) -> Option<&Snapshot> {
        let by = |id: Option<&str>| {
            let mut reviews = self.reviews.iter();
            reviews.find(|review| match id {
                Some(id) => review.id.as_deref() == Some(id),
                None => review.id.is_none() && review.scenario == row.name,
            })
        };
        let id = Some(row.id.as_str()).filter(|id| !id.is_empty());
        id.and_then(|id| by(Some(id))).or_else(|| by(None))
    }
}

/// What tells the reviews of a feature apart.
fn key(review: &Snapshot) -> (Option<&str>, Option<&str>) {
    match &review.id {
        Some(id) => (Some(id), None),
        None => (None, Some(&review.scenario)),
    }
}
