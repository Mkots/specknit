//! How the reviews of a change are shown.

use super::{Reviews, Seen, State};
use crate::error::Outcome;
use crate::output::Report;

/// What nobody should read into a signature.
const MEANING: &str = "A signature shows whose key was used. It proves neither that the verdict is right nor that the \
    reviewer was independent.";

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Counts => "counts",
            Self::Outdated => "outdated",
            Self::ByAuthor => "by an author",
            Self::NotAllowed => "not allowed",
            Self::Unsigned => "without a valid signature",
            Self::Unreadable => "unreadable",
        }
    }
}

impl Seen {
    /// The verdict in one line, without its notes.
    pub fn line(&self) -> String {
        let name = self.reviewer.as_deref().unwrap_or("somebody");
        let agent = if self.is_agent { " (agent)" } else { "" };
        let verdict = self.verdict.map_or("unknown", super::Verdict::as_str);
        let reason = self.reason.iter().map(|reason| format!(": {reason}"));
        let reason: String = reason.collect();
        format!("{name}{agent}  {verdict}{reason}")
    }
}

impl Reviews {
    pub fn authors_line(&self) -> String {
        let names = self.authors.iter().map(|author| match author.confirmed {
            true => author.name.clone(),
            false => format!("{} (unconfirmed)", author.name),
        });
        let names: Vec<String> = names.collect();
        match names.is_empty() {
            true => "Nobody has a part in the change".to_string(),
            false => format!("Made by {}", names.join(", ")),
        }
    }

    // [impl:change-review/fr-008-report#1]
    /// What the gate says about reviews beside its findings.
    pub fn lines(&self) -> Vec<String> {
        if self.demands.is_empty() {
            return vec!["no committed file of the change needs one".to_string()];
        }
        let mut lines = vec![self.authors_line()];
        for seen in &self.verdicts {
            let state = match seen.state {
                State::Counts => String::new(),
                state => format!("  {}", state.as_str()),
            };
            lines.push(format!("{}{state}  {}", seen.line(), seen.file));
            lines.extend(seen.notes.iter().map(|note| format!("    {note}")));
        }
        if self.verdicts.iter().any(|seen| seen.state == State::Counts) {
            lines.push(MEANING.to_string());
        }
        lines
    }
}

// [impl:change-review/fr-009#1]
impl Report for Reviews {
    fn text(&self) -> String {
        let short = |commit: &str| commit.get(..12).unwrap_or(commit).to_string();
        let base = &self.trusted_base;
        let mut lines = vec![format!(
            "The change from {} to {}, with the settings of {base}",
            short(&self.merge_base),
            short(&self.head),
        )];
        lines.extend(self.lines().into_iter().map(|line| format!("  {line}")));
        for demand in &self.demands {
            let who = match demand.require_person {
                true => ", by a person",
                false => "",
            };
            lines.push(String::new());
            lines.push(match &demand.accepted_by[..] {
                [] => format!("✘ {} needs a review{who}", demand.paths.join(", ")),
                names => format!(
                    "✔ {} accepted by {}",
                    demand.paths.join(", "),
                    names.join(", ")
                ),
            });
            lines.extend(demand.files.iter().map(|file| format!("    {file}")));
            if !demand.is_met() {
                lines.push(format!("    {}", demand.who()));
            }
        }
        let problems = self.problems();
        if !problems.is_empty() {
            lines.push(String::new());
            lines.extend(problems.into_iter().map(|problem| format!("✘ {problem}")));
        }
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        Outcome::of(self.ok)
    }
}

impl super::Demand {
    /// Who can help.
    pub fn who(&self) -> String {
        match self.reviewers.is_empty() {
            true => "everybody who may review it has a part in the change".to_string(),
            false => format!(
                "{} can run `specknit review accept` or `specknit review reject`",
                self.reviewers.join(" or ")
            ),
        }
    }
}

impl Reviews {
    /// What is wrong besides reviews that are missing.
    fn problems(&self) -> Vec<String> {
        let rejections = self.rejections().map(|seen| {
            let name = seen.reviewer.as_deref().unwrap_or_default();
            format!("{name} rejected the change")
        });
        let doubts = self.doubts.iter().map(|doubt| {
            let commit = doubt.commit.get(..12).unwrap_or(&doubt.commit);
            format!("commit {commit}: {}", doubt.reason)
        });
        let open = self.uncommitted.iter();
        let open = open.map(|file| format!("{file} needs a review and is not committed"));
        rejections.chain(doubts).chain(open).collect()
    }
}
