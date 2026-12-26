//! `specknit revision`: requirements whose text changed and whose revision did
//! not.
//!
//! The comparison is the one of [`crate::review`]. Whether the meaning changed
//! is up to a person: they raise the revision (`bump`), or confirm that the
//! change is editorial (`confirm`), which `record` keeps.

mod bump;
mod confirm;
mod record;
mod report;

use crate::error::Result;
use crate::git::Comparison;
use crate::review::{self, Compared, Kind};
use crate::snapshot::Snapshot;
use crate::trace::{Requirement, can_be_traced};
use similar::{ChangeTag, TextDiff};

pub use bump::{Bumped, Mention, bump};
pub use confirm::{Confirmed, Preview, confirm, preview, record};
use record::Records;
pub use report::{ADVICE, RevisionReport, Unraised};

/// Compare the working tree with the merge base of `HEAD` and `base`.
pub fn check(snapshot: &Snapshot, base: &str) -> Result<RevisionReport> {
    let comparison = Comparison::new(&snapshot.project, base)?;
    of(
        snapshot,
        review::compare(snapshot, comparison, can_be_traced)?,
    )
}

// [impl:revision/fr-001#1]
/// The same for a comparison that somebody made already.
pub fn of(snapshot: &Snapshot, compared: Compared) -> Result<RevisionReport> {
    let (project, after) = (&snapshot.project, snapshot.requirements()?);
    let earlier = compared.before.requirements()?;
    let (mut unraised, mut confirmed) = (Vec::new(), Vec::new());
    for change in compared.review.changes {
        let (Kind::Edited, Some(old), Some(new)) = (change.kind, &change.before, &change.after)
        else {
            continue;
        };
        let at = |items: &[Requirement], file: &str, line: usize| {
            let is_it = |item: &Requirement| item.file == file && item.line == line;
            items.iter().position(is_it)
        };
        let before = at(&earlier.items, &old.file, old.line);
        let has_links = before.is_some_and(|at| !earlier.items[at].links.is_empty());
        let index = at(&after.items, &new.file, new.line);
        let is_design = index.is_some_and(|index| after.graph.is_design(index));
        if !has_links || is_design {
            continue;
        }
        let texts = [old, new].map(|side| text(side.title.as_deref(), &side.statement));
        let found = Unraised {
            id: new.id.clone(),
            title: new.title.clone(),
            file: new.file.clone(),
            line: new.line,
            diff: diff(&texts[0], &texts[1]),
            texts,
        };
        let records = Records::load(project, &found.file)?;
        if records.covers(&found.id, &found.texts) {
            confirmed.push(found);
        } else {
            unraised.push(found);
        }
    }
    Ok(RevisionReport {
        ok: unraised.is_empty(),
        comparison: compared.review.comparison,
        unraised,
        confirmed,
    })
}

/// Title and statement. Only words count, see [`review::same_text`].
fn text(title: Option<&str>, statement: &str) -> String {
    let title = title.into_iter().map(str::to_string);
    let lines = statement.lines().map(|line| line.trim_end().to_string());
    let lines: Vec<String> = title.chain(lines).collect();
    lines.join("\n").trim_end().to_string() + "\n"
}

/// The lines that are gone and those that are new.
fn diff(old: &str, new: &str) -> Vec<String> {
    let diff = TextDiff::from_lines(old, new);
    let lines = diff.iter_all_changes().filter_map(|change| {
        let mark = match change.tag() {
            ChangeTag::Delete => '-',
            ChangeTag::Insert => '+',
            ChangeTag::Equal => return None,
        };
        let line = change.value().trim_end();
        (!line.is_empty()).then(|| format!("{mark} {line}"))
    });
    lines.collect()
}
