//! The files that lead to no requirement, and how they are shown.

use serde::Serialize;

use crate::error::Outcome;
use crate::git::Comparison;
use crate::output::Report;
use crate::publish::{Publish, code, enumerate, place, prose};

#[derive(Debug, Serialize)]
pub struct UntracedReport {
    /// Whether the command succeeds. Without `strict` it always does.
    pub ok: bool,
    /// Whether a gap makes the command fail.
    pub strict: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comparison: Option<Comparison>,
    /// The part of the project that was asked for. Empty for all of it.
    pub paths: Vec<String>,
    /// Source and test files in the working tree.
    pub inspected: usize,
    pub linked: usize,
    /// With a comparison, only those that it adds.
    pub gaps: Vec<Gap>,
    /// With a comparison, the files that had no link before either.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub already_untraced: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unsupported: Option<Vec<LeftOut>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ignored: Option<Vec<LeftOut>>,
}

/// A file that leads to no requirement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Gap {
    pub file: String,
    pub kind: Kind,
    /// Set for a comparison.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<Cause>,
    /// None of them fits a requirement.
    pub tags: Vec<Tag>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Untagged,
    Unlinked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Cause {
    /// The file is new.
    New,
    /// It led to a requirement at the base.
    LostLink,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tag {
    pub id: String,
    pub line: usize,
}

/// A path that was not inspected.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct LeftOut {
    pub path: String,
    pub reason: String,
}

impl Cause {
    fn as_str(self) -> &'static str {
        match self {
            Self::New => "new file",
            Self::LostLink => "lost its last link",
        }
    }
}

impl UntracedReport {
    fn of_kind(&self, kind: Kind) -> impl Iterator<Item = &Gap> {
        self.gaps.iter().filter(move |gap| gap.kind == kind)
    }

    /// Gaps that do not make the command fail.
    fn is_advice(&self) -> bool {
        !self.strict && !self.gaps.is_empty()
    }
}

impl Report for UntracedReport {
    // [impl:untraced/fr-006#1]
    fn text(&self) -> String {
        let mut lines = Vec::new();
        if let Some(comparison) = &self.comparison {
            lines.extend([comparison.heading(), String::new()]);
        }
        let mut part = |title: &str, entries: Vec<String>| {
            if !entries.is_empty() {
                lines.push(title.to_string());
                lines.extend(entries.iter().map(|entry| format!("  {entry}")));
                lines.push(String::new());
            }
        };
        for (kind, title) in [
            (Kind::Untagged, "Files without a tag"),
            (Kind::Unlinked, "Files whose tags fit no requirement"),
        ] {
            let mut entries = Vec::new();
            for gap in self.of_kind(kind) {
                let cause = gap.cause.map(Cause::as_str);
                let cause = cause.map_or(String::new(), |cause| format!("  {cause}"));
                entries.push(format!("{}{cause}", gap.file));
                let tags = gap.tags.iter();
                entries.extend(tags.map(|tag| format!("  • {}  line {}", tag.id, tag.line)));
            }
            part(title, entries);
        }
        for (paths, title) in [
            (&self.unsupported, "Not supported by flashtrace"),
            (&self.ignored, "Ignored"),
        ] {
            let paths = paths.iter().flatten();
            let paths = paths.map(|left_out| format!("{}  {}", left_out.path, left_out.reason));
            part(title, paths.collect());
        }
        lines.push("Summary".to_string());
        let counts = self.counts().into_iter();
        lines.extend(counts.map(|(name, count)| format!("  {name:<17} {count}")));
        lines.push(String::new());
        if self.inspected == 0 {
            lines.push(
                "No file was inspected. --show-ignored and --include-unsupported name what was \
                 left out."
                    .to_string(),
            );
        }
        if self.is_advice() {
            lines.push("This is advice. With --strict, these files are defects.".to_string());
        }
        lines.push(if self.ok { "ok" } else { "not ok" }.to_string());
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        Outcome::of(self.ok)
    }
}

impl Publish for UntracedReport {
    const COMMAND: &'static str = "untraced";
    const TEMPLATE: &'static str = include_str!("../../assets/reports/untraced.html");

    fn outcome(&self) -> Outcome {
        Report::outcome(self)
    }

    fn counts(&self) -> Vec<(&'static str, usize)> {
        let mut counts = vec![
            ("inspected", self.inspected),
            ("linked", self.linked),
            ("untagged", self.of_kind(Kind::Untagged).count()),
            ("unlinked", self.of_kind(Kind::Unlinked).count()),
        ];
        counts.extend(
            self.already_untraced
                .map(|count| ("already untraced", count)),
        );
        let left_out = [
            ("unsupported", &self.unsupported),
            ("ignored", &self.ignored),
        ];
        for (name, paths) in left_out {
            counts.extend(paths.as_ref().map(|paths| (name, paths.len())));
        }
        counts
    }

    fn entries(&self) -> Vec<String> {
        let mut entries = Vec::new();
        if self.is_advice() {
            entries.push(prose("These files are advice and do not fail the command."));
        }
        entries.extend(self.gaps.iter().map(|gap| {
            let what = match gap.kind {
                Kind::Untagged => "has no tag".to_string(),
                Kind::Unlinked => {
                    let tags = gap.tags.iter().map(|tag| code(&tag.id));
                    format!("no requirement for {}", enumerate(tags.collect()))
                }
            };
            let cause = gap.cause.map(Cause::as_str);
            let cause = cause.map_or(String::new(), |cause| format!(", {cause}"));
            format!("{} {what}{cause}", place(&gap.file, None))
        }));
        entries
    }
}
