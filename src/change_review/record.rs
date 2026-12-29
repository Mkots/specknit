//! The record of a verdict: a text that says what it is about, and its signature in
//! a file beside it.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{Error, Result};

/// From the root of the project.
pub const DIR: &str = ".specify/change-reviews";
/// What the signatures are for.
pub const NAMESPACE: &str = "specknit-change-review";
/// Behind the name of the record.
pub const SIGNATURE: &str = ".sig";

/// The format. A reader refuses every other one.
const VERSION: u64 = 1;

/// Whether a file of the project is a record of a review or its signature. Such files
/// are no part of a change.
pub fn is_record(file: &str) -> bool {
    let name = file.strip_prefix(DIR).and_then(|f| f.strip_prefix('/'));
    name.is_some_and(|name| {
        let is_known = name.ends_with(".json") || name.ends_with(".json.sig");
        !name.contains('/') && is_known
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Accepted,
    Rejected,
}

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Rejected => "rejected",
        }
    }
}

// [impl:change-review/fr-004#1]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Statement {
    pub version: u64,
    pub reviewer: String,
    pub verdict: Verdict,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub about: Subject,
}

/// What a verdict is about. If something here is different, it no longer counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Subject {
    /// The place of the project in its repository.
    pub project: String,
    /// The changed files, with mode and content.
    pub files: BTreeMap<String, Sides>,
    /// The requirements behind them, with revision and a digest of the text.
    pub requirements: BTreeMap<String, String>,
    /// A digest of `specknit.toml` in the trusted base.
    pub settings: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sides {
    pub before: Option<String>,
    pub after: Option<String>,
}

impl Statement {
    pub fn new(reviewer: &str, verdict: Verdict, reason: Option<String>, about: Subject) -> Self {
        Self {
            version: VERSION,
            reviewer: reviewer.to_string(),
            verdict,
            reason,
            about,
        }
    }

    pub fn parse(text: &str) -> std::result::Result<Self, String> {
        #[derive(Deserialize)]
        struct Versioned {
            version: u64,
        }
        let unreadable = |error: serde_json::Error| format!("it cannot be read: {error}");
        let Versioned { version } = serde_json::from_str(text).map_err(unreadable)?;
        if version != VERSION {
            return Err(format!(
                "it has the format {version}, which this version of specknit does not know"
            ));
        }
        serde_json::from_str(text).map_err(unreadable)
    }

    pub fn text(&self) -> Result<String> {
        let text = serde_json::to_string_pretty(self).map_err(Error::Json)?;
        Ok(text + "\n")
    }

    /// The name of its file, from the root of the project. One reviewer has one
    /// verdict about one state.
    pub fn file(&self) -> Result<String> {
        let about = serde_json::to_string(&self.about).map_err(Error::Json)?;
        let id = digest(&about);
        Ok(format!("{DIR}/{}-{}.json", self.reviewer, &id[..16]))
    }
}

pub fn digest(text: &str) -> String {
    let hash = Sha256::digest(text.as_bytes());
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

impl Subject {
    // [impl:change-review/fr-003-reasons#1]
    /// What is different now, one line each.
    pub fn differences(&self, now: &Self) -> Vec<String> {
        let has_common = |file: &String| now.files.contains_key(file);
        if self.project != now.project || !self.files.keys().any(has_common) {
            return vec!["it is about another change".to_string()];
        }
        let mut found = Vec::new();
        let files: BTreeSet<&String> = self.files.keys().chain(now.files.keys()).collect();
        for file in files {
            match (self.files.get(file), now.files.get(file)) {
                (Some(then), Some(now)) if then == now => {}
                (Some(then), Some(now)) if then.after == now.after => {
                    found.push(format!("{file} is another one on the main branch now"));
                }
                (Some(_), Some(_)) => found.push(format!("{file} changed since")),
                (None, _) => found.push(format!("{file} was not in the change")),
                (_, None) => found.push(format!("{file} is not in the change any more")),
            }
        }
        let (then, after) = (&self.requirements, &now.requirements);
        let keys: BTreeSet<&String> = then.keys().chain(after.keys()).collect();
        for key in keys {
            let revision = |state: &String| {
                let revision = state.split(' ').next().unwrap_or_default();
                format!("#{revision}")
            };
            match (then.get(key), after.get(key)) {
                (Some(old), Some(new)) if old == new => {}
                (Some(old), Some(new)) if revision(old) != revision(new) => {
                    let (old, new) = (revision(old), revision(new));
                    found.push(format!("{key} is at {new}, and was at {old}"));
                }
                (Some(_), Some(_)) => found.push(format!("{key} has another text")),
                (None, _) => found.push(format!("{key} was not behind the change")),
                (_, None) => found.push(format!("{key} is not behind the change any more")),
            }
        }
        if self.settings != now.settings {
            found.push("the settings of the trusted base changed".to_string());
        }
        found
    }
}
