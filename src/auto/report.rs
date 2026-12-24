//! How the status is shown.

use super::Blocked;
use super::record::{Attempt, FailingTest, Outcome, Reviewer};
use super::status::{Status, Step};
use crate::error::Outcome as Verdict;
use crate::output::Report;

/// A title with indented entries, or nothing without entries.
pub fn block(lines: &mut Vec<String>, title: &str, entries: &[String]) {
    if !entries.is_empty() {
        lines.push(title.to_string());
        let entries = entries.iter().map(|entry| entry.replace('\n', "\n  "));
        lines.extend(entries.map(|entry| format!("  {entry}")));
    }
}

impl Report for Blocked {
    fn text(&self) -> String {
        let mut lines = vec![format!("{} cannot start yet", self.feature)];
        for blocker in &self.blockers {
            lines.push(format!("  ✘ {}", blocker.message));
            lines.push(format!("    {}", blocker.needed));
        }
        lines.join("\n")
    }
}

impl Attempt {
    fn line(&self) -> String {
        let name = format!("{} #{}", self.task, self.number);
        let Some(end) = &self.end else {
            return format!("{name}  running since {}", self.began_at);
        };
        let mut line = match &end.outcome {
            Outcome::Accepted(acceptance) => {
                let test = match &acceptance.failing_test {
                    FailingTest::Seen(text) => format!("failing test before: {text}"),
                    FailingTest::None(why) => format!("no failing test before: {why}"),
                };
                let reviewer = match acceptance.reviewer {
                    Reviewer::Independent => "independent review",
                    Reviewer::SameSession => "review that was NOT independent",
                };
                let mut line = format!(
                    "{name}  accepted\nchecks: {}\n{test}\n{reviewer}: {}",
                    acceptance.checks.join("; "),
                    acceptance.review
                );
                if let Some(reason) = &acceptance.reopened {
                    line += &format!("\nopened again: {reason}");
                }
                line
            }
            Outcome::Failed {
                reason, evidence, ..
            } => format!("{name}  failed: {reason}\nevidence: {evidence}"),
            Outcome::Interrupted => format!("{name}  interrupted"),
        };
        for widened in &self.widened {
            line += &format!("\nscope with {}: {}", widened.path, widened.reason);
        }
        line.replace('\n', "\n    ")
    }
}

impl Report for Status {
    // [impl:auto/fr-012#1]
    fn text(&self) -> String {
        let mut lines = vec![
            format!(
                "Feature     {} (ID group {})",
                self.feature_directory, self.group
            ),
            format!("Controller  {}", self.controller),
            format!("Next step   {}", self.next.text()),
        ];
        lines.extend(
            self.reasons
                .iter()
                .map(|reason| format!("            {reason}")),
        );
        lines.push(String::new());
        let offered = self.offered.iter().map(|t| format!("{}  {}", t.id, t.text));
        let running = self.running.iter();
        let running =
            running.map(|r| format!("{}  attempt {} since {}", r.task, r.attempt, r.since));
        let unready = |tasks: &[crate::task_graph::Unready]| -> Vec<String> {
            let tasks = tasks.iter();
            tasks
                .map(|t| format!("{}  {}", t.place.id, t.why()))
                .collect()
        };
        let aside = self
            .set_aside
            .iter()
            .map(|t| format!("{}  {}", t.task, t.reason));
        let recheck = self.recheck.iter();
        let recheck = recheck.map(|t| format!("{}  {}", t.task, t.reasons.join(", ")));
        let rounds = self.rounds.iter().enumerate().map(|(index, round)| {
            let added = if round.added.is_empty() {
                "nothing new".to_string()
            } else {
                format!("added {}", round.added.join(", "))
            };
            let questions = round.questions.iter().map(|q| format!("\nquestion: {q}"));
            format!("{}  {added}{}", index + 1, questions.collect::<String>())
        });
        let failed = self
            .failed_checks
            .iter()
            .map(|check| check.reasons.join("; "));
        let finished = self.finished.iter().flat_map(|finished| {
            let tests = finished.tests.iter().map(|test| format!("tests: {test}"));
            let known = finished.known_defects.iter();
            let known = known.map(|defect| format!("defect from before the start: {defect}"));
            tests.chain(known).collect::<Vec<_>>()
        });
        let list = |ids: &[String]| -> Vec<String> {
            (!ids.is_empty())
                .then(|| ids.join(", "))
                .into_iter()
                .collect()
        };
        for (title, entries) in [
            ("Can start now", offered.collect()),
            ("Running", running.collect()),
            (
                "Waiting for another task to get out of the way",
                unready(&self.waiting),
            ),
            ("Blocked", unready(&self.blocked)),
            ("Set aside", aside.collect()),
            ("Accepted", list(&self.accepted)),
            (
                "Done before, or confirmed by the user",
                list(&self.done_before),
            ),
            ("Accepted, but outdated", recheck.collect()),
            (
                "Attempts",
                self.attempts.iter().map(Attempt::line).collect(),
            ),
            ("Rounds of convergence", rounds.collect()),
            ("Failed final checks", failed.collect()),
            ("Final check", finished.collect()),
        ] {
            block(&mut lines, title, &entries);
        }
        lines.join("\n")
    }

    /// A stop needs somebody's attention.
    fn outcome(&self) -> Verdict {
        Verdict::of(self.next != Step::Stop)
    }
}
