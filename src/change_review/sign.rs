//! `specknit review accept` and `reject`: the only place that writes a verdict.

use serde::Serialize;

use super::record::{NAMESPACE, SIGNATURE, Statement};
use super::{Reviews, Verdict, assess, change, is_record};
use crate::error::{Error, Result};
use crate::files;
use crate::git::{self, TrustedBase};
use crate::output::Report;
use crate::project::Project;
use crate::scenarios::ask;
use crate::snapshot::Snapshot;
use crate::ssh::{self, Signer};

/// What is about to be signed.
#[derive(Debug, Serialize)]
pub struct Preview {
    pub statement: Statement,
    /// The settings say that a program uses the key.
    pub is_agent: bool,
    #[serde(skip)]
    reviews: Reviews,
}

#[derive(Debug, Serialize)]
pub struct Recorded {
    pub reviewer: String,
    pub verdict: Verdict,
    pub file: String,
    pub signature: String,
}

// [impl:change-review/fr-005#1]
/// The verdict of whoever has the key that Git uses here, or why they cannot give one.
pub fn prepare(
    snapshot: &Snapshot,
    base: &TrustedBase,
    verdict: Verdict,
    reason: Option<String>,
) -> Result<Preview> {
    let project = &snapshot.project;
    let reason = reason.filter(|reason| !reason.trim().is_empty());
    if verdict == Verdict::Rejected && reason.is_none() {
        return Err(Error::usage("a rejection needs a reason"));
    }
    let name = &base.name;
    let reviews = assess(snapshot, base)?
        .filter(|reviews| !reviews.demands.is_empty())
        .ok_or_else(|| {
            Error::usage(format!(
                "no committed file of this change needs a review by coordination.reviews on {name}"
            ))
        })?;
    let mut open = git::working_tree(project)?.files.into_keys();
    if let Some(file) = open.find(|file| !is_record(file)) {
        return Err(Error::usage(format!(
            "{file} is not committed, and a review is only about what is; commit or remove it"
        )));
    }
    let people = change::people(&reviews.settings);
    let probe = "Who am I?\n";
    let signature = ssh::sign(&git::runner(project), NAMESPACE, probe)?;
    let reviewer = match ssh::verify(&people, NAMESPACE, probe, &signature)? {
        Signer::Member(name) => name,
        Signer::Unknown(key) => {
            return Err(Error::usage(format!(
                "your key {key} belongs to nobody in [coordination] on {name}"
            )));
        }
        Signer::Bad | Signer::None => {
            return Err(Error::usage("your signature cannot be checked"));
        }
    };
    if reviews.authors.iter().any(|author| author.name == reviewer) {
        return Err(Error::usage(format!(
            "{reviewer} has a part in the change, so somebody else has to review it"
        )));
    }
    let mut demands = reviews.demands.iter();
    if !demands.any(|demand| demand.reviewers.contains(&reviewer)) {
        return Err(Error::usage(format!(
            "{reviewer} may review none of the changed files, says coordination.reviews on {name}"
        )));
    }
    Ok(Preview {
        is_agent: reviews.settings.agents.contains(&reviewer),
        statement: Statement::new(&reviewer, verdict, reason, reviews.subject.clone()),
        reviews,
    })
}

/// Ask a person on the terminal. It is an error if there is none, as for an agent, or
/// if the answer is not yes. Nobody asks an agent with a key of its own.
pub fn confirm(preview: &Preview) -> Result<()> {
    if preview.is_agent {
        return Ok(());
    }
    let (question, command) = match preview.statement.verdict {
        Verdict::Accepted => (
            "Did you look at this change, and do you accept it? Type yes to sign that",
            "specknit review accept",
        ),
        Verdict::Rejected => (
            "Do you reject this change? Type yes to sign that",
            "specknit review reject",
        ),
    };
    match ask(&preview.text(), question, command)? {
        true => Ok(()),
        false => Err(Error::usage(
            "the answer was not yes, so nothing was recorded",
        )),
    }
}

// [impl:change-review/fr-005-sign#1]
/// Sign and write what the preview showed. The caller has to have called [`confirm`].
pub fn record(project: &Project, preview: &Preview) -> Result<Recorded> {
    let statement = &preview.statement;
    let text = statement.text()?;
    let signed = ssh::sign(&git::runner(project), NAMESPACE, &text)?;
    let file = statement.file()?;
    let signature = format!("{file}{SIGNATURE}");
    let root = project.root();
    files::replace(root, &root.join(&file), &text)?;
    files::replace(root, &root.join(&signature), &signed)?;
    Ok(Recorded {
        reviewer: statement.reviewer.clone(),
        verdict: statement.verdict,
        file,
        signature,
    })
}

impl Report for Preview {
    fn text(&self) -> String {
        let Statement {
            reviewer,
            verdict,
            reason,
            about,
            ..
        } = &self.statement;
        let short = |commit: &str| commit.get(..12).unwrap_or(commit).to_string();
        let (from, to) = (short(&self.reviews.merge_base), short(&self.reviews.head));
        let mut lines = vec![
            format!(
                "The change from {from} to {to}, {} by {reviewer}",
                verdict.as_str()
            ),
            format!("Read it with `git diff {from} {to}`"),
        ];
        lines.extend(reason.iter().map(|reason| format!("Reason: {reason}")));
        lines.extend([String::new(), "Files".to_string()]);
        lines.extend(about.files.iter().map(|(file, sides)| {
            let what = match (&sides.before, &sides.after) {
                (None, _) => "added",
                (_, None) => "deleted",
                _ => "modified",
            };
            format!("  {file}  {what}")
        }));
        if !about.requirements.is_empty() {
            lines.extend([String::new(), "Requirements behind them".to_string()]);
            lines.extend(about.requirements.iter().map(|(key, state)| {
                let revision = state.split(' ').next().unwrap_or_default();
                format!("  {key}#{revision}")
            }));
        }
        lines.push(String::new());
        lines.push(self.reviews.authors_line());
        lines.join("\n")
    }
}

impl Report for Recorded {
    fn text(&self) -> String {
        let Self {
            reviewer,
            verdict,
            file,
            signature,
        } = self;
        format!(
            "{reviewer} {} the change, in {file}\nCommit it with {signature} to the branch of the change. That alone does not outdate the review.",
            verdict.as_str()
        )
    }
}
