//! What `specknit revision check` found, and how it is shown.

use serde::Serialize;

use crate::error::Outcome;
use crate::git::Comparison;
use crate::output::Report;

#[derive(Debug, Serialize)]
pub struct RevisionReport {
    pub ok: bool,
    #[serde(flatten)]
    pub comparison: Comparison,
    /// Another text at the same revision.
    pub unraised: Vec<Unraised>,
    /// The same, and a person confirmed that the meaning did not change.
    pub confirmed: Vec<Unraised>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unraised {
    pub id: String,
    pub title: Option<String>,
    pub file: String,
    pub line: usize,
    /// The lines that are gone, with `-`, and those that are new, with `+`.
    pub diff: Vec<String>,
    /// Before and after.
    #[serde(skip)]
    pub(super) texts: [String; 2],
}

impl Unraised {
    fn lines(&self, lines: &mut Vec<String>) {
        lines.push(format!("{}  {}:{}", self.id, self.file, self.line));
        lines.extend(self.diff.iter().map(|line| format!("    {line}")));
    }
}

/// What a person can do about it.
pub const ADVICE: &str = "If the meaning changed, run `specknit revision bump` and revisit the code and \
                          tests. If not, a person confirms that with `specknit revision confirm`.";

impl Report for RevisionReport {
    // [impl:revision/fr-002#1]
    fn text(&self) -> String {
        let mut lines = vec![self.comparison.heading(), String::new()];
        for change in &self.unraised {
            change.lines(&mut lines);
            lines.push(String::new());
        }
        if !self.confirmed.is_empty() {
            lines.push("Confirmed as editorial".to_string());
            let places = self.confirmed.iter();
            lines.extend(places.map(|c| format!("  {}  {}:{}", c.id, c.file, c.line)));
            lines.push(String::new());
        }
        lines.push(match self.unraised.len() {
            0 => "No text changed without a revision.".to_string(),
            1 => "1 text changed, and its revision did not.".to_string(),
            count => format!("{count} texts changed, and their revisions did not."),
        });
        if !self.ok {
            lines.push(ADVICE.to_string());
        }
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        Outcome::of(self.ok)
    }
}
