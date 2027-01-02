//! What the three results of a pair mean together.

use std::fmt::Write as _;

use serde::Serialize;

use super::VERSION;
use super::plan::{LeftOut, Pair, Plan, Restored, short};
use super::runs::{Ended, Runs};
use crate::impact::JointCode;
use crate::output::Report;

/// These names stay the same. What needs somebody comes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Conclusion {
    /// The old test fails on the new code, and the requirement is the same.
    NeedsAttention,
    /// It fails, and the requirement says something else now.
    NewRevision,
    Inconclusive,
    /// It passes, which does not prove that both tests check the same.
    NoDifference,
}

#[derive(Debug, Serialize)]
pub struct Answer {
    #[serde(flatten)]
    pub pair: Pair,
    pub result: Conclusion,
    pub reason: String,
}

#[derive(Debug, Serialize)]
pub struct Evaluation {
    pub version: u32,
    pub revision: String,
    pub base: String,
    pub head: String,
    /// What the old tests on the new code had from the base.
    pub restored: Vec<Restored>,
    pub answers: Vec<Answer>,
    /// Inconclusive as well, without a run.
    pub left_out: Vec<LeftOut>,
}

// [impl:replay/fr-004#1]
/// `runs` are those of the old test on the old code, of the new one on the new
/// code, and of the old one on the new code.
pub fn answer(pair: &Pair, [old, new, crossed]: &[Runs; 3]) -> Answer {
    let (result, reason) = decide(pair, old.ended(pair), new.ended(pair), crossed.ended(pair));
    Answer {
        pair: pair.clone(),
        result,
        reason,
    }
}

type Found = std::result::Result<Ended, String>;

fn decide(pair: &Pair, old: Found, new: Found, crossed: Found) -> (Conclusion, String) {
    let unclear = |what: &str, why: &str| (Conclusion::Inconclusive, format!("{what}: {why}"));
    let old = match old {
        Err(why) => return unclear("the old test on the old code", &why),
        Ok(old) if !old.passed => {
            let reason = "the old test failed on the old code already";
            return (Conclusion::Inconclusive, reason.to_string());
        }
        Ok(old) => old,
    };
    match new {
        Err(why) => return unclear("the new test on the new code", &why),
        Ok(new) if !new.passed => {
            let reason = "the new test fails on the new code";
            return (Conclusion::Inconclusive, reason.to_string());
        }
        Ok(_) => {}
    }
    let crossed = match crossed {
        Err(why) => return unclear("the old test on the new code", &why),
        Ok(crossed) => crossed,
    };
    if crossed.passed {
        return match crossed.cases == old.cases {
            true => (
                Conclusion::NoDifference,
                "the old test passes on the new code".to_string(),
            ),
            false => unclear(
                "the old test on the new code",
                "it has other cases than on the old code",
            ),
        };
    }
    // [impl:replay/fr-006#1]
    if pair.is_revised {
        let reason = "the old test fails on the new code, and the requirement has a new revision";
        return (Conclusion::NewRevision, reason.to_string());
    }
    let requirement = match pair.code {
        JointCode::NewRevision => "the new revision of the requirement has the same text",
        JointCode::TextChanged => "the text of the requirement changed without a new revision",
        _ => "the requirement is the same",
    };
    let reason = format!("the old test fails on the new code, and {requirement}");
    (Conclusion::NeedsAttention, reason)
}

impl Conclusion {
    fn words(self) -> &'static str {
        match self {
            Self::NeedsAttention => "Needs attention",
            Self::NewRevision => "Changed with the requirement",
            Self::Inconclusive => "Inconclusive",
            Self::NoDifference => "No difference found",
        }
    }
}

impl Evaluation {
    pub fn new(plan: Plan, mut answers: Vec<Answer>) -> Self {
        answers.sort_by_key(|answer| answer.result);
        Self {
            version: VERSION,
            revision: plan.revision,
            base: plan.base,
            head: plan.head,
            restored: plan.restore,
            answers,
            left_out: plan.left_out,
        }
    }
}

// [impl:replay/fr-007#1]
/// The outcome is always clean: this is advice.
impl Report for Evaluation {
    fn text(&self) -> String {
        let (base, head) = (short(&self.base), short(&self.head));
        let mut text = format!("Old tests of {base} on the new code of {head}\n");
        if self.answers.is_empty() && self.left_out.is_empty() {
            let _ = write!(
                text,
                "\nNo test changed together with its code since {}",
                self.revision
            );
            return text;
        }
        for result in [
            Conclusion::NeedsAttention,
            Conclusion::NewRevision,
            Conclusion::Inconclusive,
            Conclusion::NoDifference,
        ] {
            let answers = self.answers.iter().filter(|answer| answer.result == result);
            let mut lines = Vec::new();
            for Answer { pair, reason, .. } in answers {
                lines.push(format!("{}  {}", pair.requirement, pair.test));
                lines.push(format!("    {}: {reason}", pair.file));
                lines.push(format!("    from the base: {}", pair.restore.join(", ")));
                let notes = pair.notes.iter();
                lines.extend(notes.map(|note| format!("    there can be more: {note}")));
            }
            if result == Conclusion::Inconclusive {
                lines.extend(self.left_out.iter().map(LeftOut::text));
            }
            if !lines.is_empty() {
                let _ = write!(text, "\n{}\n  {}\n", result.words(), lines.join("\n  "));
            }
        }
        let has = |result| self.answers.iter().any(|answer| answer.result == result);
        if has(Conclusion::NeedsAttention) {
            text += "\nEither the behaviour changed, or the old test does not fit the new code. Somebody has to look.\n";
        }
        if has(Conclusion::NoDifference) {
            text += "\nNo difference does not prove that both tests check the same.\n";
        }
        text.trim_end().to_string()
    }
}
