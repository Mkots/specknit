//! `specknit revision confirm`: a person says that a change is editorial.

use serde::Serialize;

use super::record::{self, Records};
use super::{RevisionReport, Unraised};
use crate::error::{Error, Result};
use crate::output::Report;
use crate::project::Project;
use crate::scenarios::ask;
use crate::snapshot::Snapshot;

/// What a person has to read before they confirm it.
#[derive(Debug, Serialize)]
pub struct Preview {
    pub id: String,
    pub file: String,
    pub line: usize,
    pub before: String,
    pub after: String,
    #[serde(skip)]
    change: Unraised,
}

#[derive(Debug, Serialize)]
pub struct Confirmed {
    pub id: String,
    /// Where it was recorded.
    pub file: String,
}

/// The change of a requirement, named with or without its revision.
pub fn preview(snapshot: &Snapshot, base: &str, id: &str) -> Result<Preview> {
    let RevisionReport {
        unraised,
        confirmed,
        ..
    } = super::check(snapshot, base)?;
    let id = super::bump::full_id(id);
    let is_it = |change: &&Unraised| {
        change.id == id || change.id.split_once('#').is_some_and(|(key, _)| key == id)
    };
    if confirmed.iter().any(|change| is_it(&change)) {
        return Err(Error::usage(format!(
            "the change of {id} is confirmed already"
        )));
    }
    let mut found = unraised.iter().filter(is_it);
    match (found.next(), found.next()) {
        (Some(change), None) => Ok(Preview {
            id: change.id.clone(),
            file: change.file.clone(),
            line: change.line,
            before: change.texts[0].clone(),
            after: change.texts[1].clone(),
            change: change.clone(),
        }),
        (Some(_), Some(_)) => Err(Error::usage(format!("{id} is defined twice"))),
        (None, _) => Err(Error::usage(format!(
            "there is nothing to confirm: the text of {id} did not change at the same revision \
             since {base}, or nothing was linked to it"
        ))),
    }
}

// [impl:revision/fr-005#1]
/// Show both texts on the terminal and ask. It is an error if there is none,
/// as for an agent, or if the answer is not yes.
pub fn confirm(preview: &Preview) -> Result<()> {
    let question =
        "Do both texts demand the same of the code and the tests? Type yes to record that";
    match ask(&preview.text(), question, "specknit revision confirm")? {
        true => Ok(()),
        false => Err(Error::usage(
            "the answer was not yes, so nothing was recorded",
        )),
    }
}

/// Record what the preview showed. The caller has to have asked a person, see
/// [`confirm`].
pub fn record(project: &Project, preview: &Preview) -> Result<Confirmed> {
    let mut records = Records::load(project, &preview.file)?;
    records.add(&preview.id, &preview.change.texts);
    records.save(project, &preview.file)?;
    Ok(Confirmed {
        id: preview.id.clone(),
        file: record::file(&preview.file),
    })
}

impl Report for Preview {
    fn text(&self) -> String {
        let mut lines = vec![format!("{}  {}:{}", self.id, self.file, self.line)];
        for (label, text) in [("Before", &self.before), ("After", &self.after)] {
            lines.extend([String::new(), label.to_string()]);
            lines.extend(text.lines().map(|line| format!("    {line}")));
        }
        lines.extend([String::new(), "Changed lines".to_string()]);
        let diff = self.change.diff.iter();
        lines.extend(diff.map(|line| format!("    {line}")));
        lines.join("\n")
    }
}

impl Report for Confirmed {
    fn text(&self) -> String {
        let Self { id, file } = self;
        format!(
            "recorded that the change of {id} is editorial, in {file}\nCommit it together with the document."
        )
    }
}
