//! The fingerprint of what a run tested, as it is written.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::Tested;

/// Fields of a report, and of what `specknit fingerprint` writes for a runner
/// whose report has no place for them. At most one of them is set.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fingerprint {
    /// What was checked out, if nothing differed from it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// What was there otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub working_tree: Option<WorkingTree>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WorkingTree {
    pub commit: String,
    pub files: BTreeMap<String, Option<String>>,
}

impl Fingerprint {
    /// `None` if nobody knows what was tested.
    pub fn read(self) -> Result<Option<Tested>, String> {
        let tested = match (self.commit, self.working_tree) {
            (None, None) => return Ok(None),
            (Some(_), Some(_)) => {
                return Err("it has a `commit`, but also a `workingTree` that differs".to_string());
            }
            (Some(commit), None) => Tested {
                commit,
                files: None,
            },
            (None, Some(tree)) => Tested {
                commit: tree.commit,
                files: Some(tree.files),
            },
        };
        let files = tested.files.iter().flatten();
        let ids = files.clone().filter_map(|(_, id)| id.as_ref());
        if let Some(id) = ids.chain([&tested.commit]).find(|id| !is_id(id)) {
            return Err(format!("`{id}` is no ID of Git"));
        }
        for (file, _) in files {
            super::specknit::relative(file)?;
        }
        Ok(Some(tested))
    }
}

fn is_id(id: &str) -> bool {
    let is_hex = |c: u8| matches!(c, b'0'..=b'9' | b'a'..=b'f');
    [40, 64].contains(&id.len()) && id.bytes().all(is_hex)
}
