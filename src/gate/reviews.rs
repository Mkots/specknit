//! From the reviews of a change to findings.

use super::report::{Check, Finding, Kind};
use super::{Gate, Request};
use crate::change_review::{self, Reviews, State};
use crate::config::Profile;
use crate::error::Result;
use crate::git::TrustedBase;
use crate::policy::Strength;

impl Gate<'_> {
    // [impl:change-review/fr-008#1]
    /// Whether the change has the reviews that the trusted base demands. The settings
    /// of the change count for nothing here. `None` if nobody demands any.
    pub(super) fn reviews(&mut self) -> Option<Reviews> {
        let Request {
            cwd,
            config,
            trusted_base,
            ..
        } = self.request;
        let project = &self.snapshot.project;
        let Some(revision) = trusted_base else {
            if !config.coordination.reviews.is_empty() {
                let mut finding = Finding::new(
                    "change_review.no_base",
                    Check::Review,
                    "the settings demand reviews of changes, and nobody knows what the change is; name a \
                     protected revision with --trusted-base",
                );
                finding.kind = Kind::Error;
                // Only a check that others rely on has to be complete.
                let strength = match config.profile {
                    Profile::Ci => Strength::Error,
                    Profile::Local => Strength::Warning,
                };
                self.results.demand(finding, strength, "unknown");
            }
            return None;
        };
        // The approvals have the finding if the revision itself is the problem.
        let base = TrustedBase::load(project, cwd, revision).ok()?;
        let reviews: Result<Option<Reviews>> = change_review::assess(self.snapshot, &base);
        let reviews = match reviews {
            Ok(reviews) => reviews?,
            Err(error) => {
                let finding = Finding::error("change_review.unusable", Check::Review, &error);
                self.results.add(finding, None);
                return None;
            }
        };
        for finding in findings(&reviews) {
            self.results.add(finding, None);
        }
        Some(reviews)
    }
}

fn findings(reviews: &Reviews) -> Vec<Finding> {
    let found = |code: &str, message: String| {
        Finding::new(format!("change_review.{code}"), Check::Review, message)
    };
    let mut findings = Vec::new();
    for demand in reviews.demands.iter().filter(|demand| !demand.is_met()) {
        let who = match demand.require_person {
            true => "a review by a person who did not make it",
            false => "a review by somebody who did not make it",
        };
        let message = match &demand.files[..] {
            [_] => format!("the change of this file needs {who}"),
            files => format!("the change of {} files needs {who}", files.len()),
        };
        let mut finding = found("missing", message);
        match &demand.files[..] {
            [file] => finding = finding.at(file, None),
            files => finding.notes.extend(files.iter().cloned()),
        }
        finding.notes.push(demand.who());
        findings.push(finding);
    }
    for seen in reviews.rejections() {
        let name = seen.reviewer.as_deref().unwrap_or_default();
        let mut finding = found("rejected", format!("{name} rejected the change"));
        finding.notes.extend(seen.reason.clone());
        findings.push(finding.at(&seen.file, None));
    }
    for seen in &reviews.verdicts {
        // Another verdict may do, so this alone is no defect. It helps to know why.
        if seen.state == State::Counts || reviews.is_met() {
            continue;
        }
        let place = format!(
            "{} is {}: {}",
            seen.file,
            seen.state.as_str(),
            seen.notes.join(", ")
        );
        let missing = |finding: &&mut Finding| finding.code == "change_review.missing";
        if let Some(finding) = findings.iter_mut().find(missing) {
            finding.notes.push(place);
        }
    }
    for doubt in &reviews.doubts {
        let commit = doubt.commit.get(..12).unwrap_or(&doubt.commit);
        let message = format!("nobody can say who made commit {commit}: {}", doubt.reason);
        findings.push(found("unknown_author", message));
    }
    for file in &reviews.uncommitted {
        let message = "this file needs a review, and is not committed";
        findings.push(found("uncommitted", message.to_string()).at(file, None));
    }
    findings
}
