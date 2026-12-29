//! Code and tests that changed together, and the rule of the policy that wants
//! a person to look at them.

use super::Gate;
use super::report::{Check, Finding, Kind};
use crate::config::Profile;
use crate::error::Error;
use crate::impact::{self, JointChanges, JointCode};
use crate::policy::{Rule, Strength};
use crate::review;

const RULE: Rule = Rule::RequireReviewOnJointChange;

impl Gate<'_> {
    /// Look for them, and demand reviews as far as the policy does.
    // [impl:joint-change/fr-007#1]
    pub(super) fn joint(&mut self, base: &str, compared: &review::Compared) -> JointChanges {
        let joint = match impact::joint(self.snapshot, compared) {
            Ok(joint) => joint,
            Err(error) => return self.joint_unknown(base, &error),
        };
        let strength = self.request.config.policy.strength(RULE);
        if strength == Strength::Off {
            return joint;
        }
        for found in joint.findings.iter().filter(|found| found.needs_review) {
            let id = found.requirement.as_deref();
            // Nobody looked at the reviews of the others.
            if id.is_some_and(|id| !self.ids.contains(id)) {
                continue;
            }
            let review = id.zip(found.test.as_deref()).and_then(|(id, test)| {
                let key = test.split('#').next().unwrap_or_default();
                let pair = (id.to_string(), key.to_string());
                self.seen.reviews.get(&pair)
            });
            let advice = match (review, &found.test) {
                (Some(true), _) => continue,
                (Some(false), _) => {
                    "Read the test, and record the review with `specknit scenarios approve`."
                }
                (None, Some(_)) => {
                    "No scenario that applies names the test for this requirement, so nobody can review it."
                }
                (None, None) => "Nothing that can be reviewed is linked to it.",
            };
            let message = match found.code {
                JointCode::Unknown | JointCode::TagRemoved => found.reason.clone(),
                _ => format!("{}, and no current review is about that", found.reason),
            };
            let mut finding = Finding::new(found.code.as_str(), Check::Review, message).about(id);
            if let Some((file, line)) = &found.place {
                finding = finding.at(file, Some(*line));
            }
            finding.notes = found.details();
            finding.notes.push(advice.to_string());
            self.results.demand(finding, strength, "not_reviewed");
        }
        joint
    }

    /// The base is there and cannot be used.
    pub(super) fn joint_unknown(&mut self, base: &str, error: &Error) -> JointChanges {
        let strength = self.request.config.policy.strength(RULE);
        let finding = Finding::error("joint.unusable", Check::Review, error);
        self.results.demand(finding, strength, "unknown");
        let reason = error.to_string();
        JointChanges::unknown(base, reason.lines().next().unwrap_or_default().to_string())
    }

    /// Only a check that others rely on has to be complete. The report says in
    /// any case that nobody looked.
    pub(super) fn joint_without_base(&mut self) {
        let config = self.request.config;
        if config.profile != Profile::Ci || config.policy.strength(RULE) != Strength::Error {
            return;
        }
        let mut finding = Finding::new(
            "joint.no_base",
            Check::Review,
            "the policy demands a review of tests that changed together with their code, and there \
             is nothing to compare with; name a revision with --revision-base",
        );
        finding.kind = Kind::Error;
        self.results.add(finding, None);
    }
}
