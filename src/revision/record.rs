//! `editorial.json`: changes of a text that did not change its meaning.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::files;
use crate::inputs::fingerprint;
use crate::output;
use crate::project::Project;

const VERSION: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Records {
    version: u32,
    confirmations: Vec<Confirmation>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Confirmation {
    /// With its revision.
    requirement: String,
    /// Fingerprints of the title and the text.
    before: String,
    after: String,
}

/// Read first, because another version can have other fields.
#[derive(Deserialize)]
struct Header {
    version: u32,
}

/// Next to the document, both from the root of the project.
pub fn file(document: &str) -> String {
    match document.rsplit_once('/') {
        Some((directory, _)) => format!("{directory}/editorial.json"),
        None => "editorial.json".to_string(),
    }
}

/// Whitespace does not count, as in the comparison.
fn fingerprint_of(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    fingerprint([words.join(" ").as_str()].into_iter())
}

impl Records {
    /// Those for a document.
    pub fn load(project: &Project, document: &str) -> Result<Self> {
        let file = file(document);
        let Some(text) = files::read_text_optional(&project.root().join(&file))? else {
            return Ok(Self {
                version: VERSION,
                confirmations: Vec::new(),
            });
        };
        let refused = |error: serde_json::Error| Error::usage(format!("{file}: {error}"));
        let Header { version } = serde_json::from_str(&text).map_err(refused)?;
        if version != VERSION {
            return Err(Error::usage(format!(
                "{file} has version {version}, and this specknit only knows version {VERSION}"
            )));
        }
        serde_json::from_str(&text).map_err(refused)
    }

    // [impl:revision/fr-006#1]
    /// Whether confirmations lead from the first of the texts to the second.
    pub fn covers(&self, id: &str, texts: &[String; 2]) -> bool {
        let [before, after] = [&texts[0], &texts[1]].map(|text| fingerprint_of(text));
        let mut reached = vec![before];
        let mut next = 0;
        while let Some(from) = reached.get(next).cloned() {
            if from == after {
                return true;
            }
            let steps = self.confirmations.iter();
            let steps = steps.filter(|step| step.requirement == id && step.before == from);
            for step in steps {
                if !reached.contains(&step.after) {
                    reached.push(step.after.clone());
                }
            }
            next += 1;
        }
        false
    }

    pub fn add(&mut self, id: &str, texts: &[String; 2]) {
        let [before, after] = [&texts[0], &texts[1]].map(|text| fingerprint_of(text));
        self.confirmations.push(Confirmation {
            requirement: id.to_string(),
            before,
            after,
        });
        self.confirmations.sort();
        self.confirmations.dedup();
    }

    pub fn save(&self, project: &Project, document: &str) -> Result<()> {
        let text = output::to_json(self)? + "\n";
        files::replace(project.root(), &project.root().join(file(document)), &text)
    }
}
