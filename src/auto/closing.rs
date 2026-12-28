//! The end of a run: rounds of convergence, and the final check.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use super::record::{FailedCheck, Finished, Round, now};
use super::status::Step;
use super::{Session, opened, read_tasks, required, snapshot};
use crate::approval;
use crate::config::{configured_inputs, review_settings};
use crate::context::Task;
use crate::error::{Error, Outcome, Result};
use crate::feature;
use crate::lint;
use crate::output::Report;
use crate::publish::Publish;
use crate::scenarios;
use crate::snapshot::Snapshot;
use crate::trace;
use crate::verify;

/// What a round of convergence brought.
#[derive(Debug, Serialize)]
pub struct RoundReport {
    pub ok: bool,
    pub round: usize,
    pub added: Vec<String>,
    pub questions: Vec<String>,
    /// Set if the round was not recorded.
    pub problems: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct FinalCheck {
    pub ok: bool,
    pub checks: Vec<Check>,
    /// Defects of other features that were there before the start.
    pub known_defects: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub name: &'static str,
    pub ok: bool,
    pub detail: String,
}

impl Check {
    fn new(name: &'static str, problems: &[String], good: &str) -> Self {
        Self {
            name,
            ok: problems.is_empty(),
            detail: if problems.is_empty() {
                good.to_string()
            } else {
                problems.join("; ")
            },
        }
    }
}

/// The defects of the whole project, without line numbers, since lines move.
pub fn defects(snapshot: &Snapshot) -> Result<Vec<String>> {
    static LINE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r":\d+").expect("the pattern is a valid constant"));
    let trace = trace::trace(snapshot, snapshot.project.root(), None)?;
    let entries = trace.into_report(None).entries().into_iter();
    Ok(entries
        .map(|entry| LINE.replace_all(&entry, "").into_owned())
        .collect())
}

/// The words of a task without its markers and punctuation, to find one that
/// says the same.
fn meaning(task: &Task) -> Vec<String> {
    static MARKS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^\s*(\[(P|US\d+)\]\s*)+|\(depends on [^)]*\)")
            .expect("the pattern is a valid constant")
    });
    let text = MARKS.replace_all(&task.text, " ").to_lowercase();
    let words = text.split(|c: char| c.is_whitespace() || "`'\"(),;".contains(c));
    let words = words.map(|word| word.trim_end_matches(['.', ':']));
    words
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

impl Session<'_> {
    // [impl:auto/fr-010#1]
    /// `specknit auto converge`: record what the convergence found. It appended
    /// its tasks to `tasks.md` before.
    pub fn converge(&mut self, questions: &[String]) -> Result<RoundReport> {
        let questions = questions
            .iter()
            .map(|question| required("--question", question));
        let questions = questions.collect::<Result<Vec<_>>>()?;
        let text = opened(&read_tasks(&self.env.project, &self.plan)?);
        let before = self.run.tasks_text.trim_end();
        let appended = text.strip_prefix(before);
        let mut problems = Vec::new();
        if appended.is_none() {
            problems.push(format!(
                "{} changed in other places than the end; undo that, or resume the run if the user \
                 did it",
                self.plan.head.tasks_file
            ));
        }
        problems.extend(self.plan.head.problems.iter().map(|p| p.message.clone()));
        let first_new = before.lines().count() + 1;
        let (old, new): (Vec<&Task>, Vec<&Task>) = self
            .plan
            .tasks()
            .iter()
            .partition(|task| task.line < first_new);
        if problems.is_empty() {
            for (index, task) in new.iter().enumerate() {
                if task.done {
                    problems.push(format!("{} is new, but its box is checked", task.id));
                }
                let mut others = old.iter().chain(&new[..index]);
                if let Some(same) = others.find(|other| meaning(other) == meaning(task)) {
                    problems.push(format!(
                        "{} says the same as {}: remove it, or say what is still missing",
                        task.id, same.id
                    ));
                }
            }
        }
        let added: Vec<String> = new.iter().map(|task| task.id.clone()).collect();

        // the step before the new tasks were there
        if let Some(open) = old.iter().find(|task| !task.done) {
            return Err(Error::usage(format!(
                "{} is open; the convergence comes after all tasks",
                open.id
            )));
        }
        if let Some(stale) = self.stale()?.first() {
            return Err(Error::usage(format!(
                "{} needs another look first: {}",
                stale.task,
                stale.reasons.join(", ")
            )));
        }
        if added.is_empty() && problems.is_empty() {
            self.expect_step(Step::Converge)?;
        }
        let limit = self.run.limits.rounds;
        if self.run.rounds.len() >= limit {
            return Err(Error::usage(format!("all {limit} rounds are used up")));
        }
        let round = self.run.rounds.len() + 1;
        if problems.is_empty() {
            let clock = self.run.tick();
            self.run.rounds.push(Round {
                at: now(),
                clock,
                added: added.clone(),
                questions: questions.clone(),
            });
            self.run.tasks_text = text;
            self.run.finished = None;
            self.save()?;
        }
        Ok(RoundReport {
            ok: problems.is_empty(),
            round,
            added,
            questions,
            problems,
        })
    }

    // [impl:auto/fr-011#1]
    /// `specknit auto finish`: check the whole tree. `tests` says what the full
    /// test suite of the project gave.
    pub fn finish(&mut self, tests: &[String]) -> Result<FinalCheck> {
        let tests = tests.iter().map(|test| required("--tests", test));
        let tests = tests.collect::<Result<Vec<_>>>()?;
        self.expect_step(Step::Finish)?;
        let (checks, known_defects) = self.final_checks()?;
        let ok = checks.iter().all(|check| check.ok);
        if ok {
            self.run.finished = Some(Finished {
                at: now(),
                tree: snapshot::capture(&self.env.project, &self.store)?,
                tests,
                known_defects: known_defects.clone(),
            });
        } else {
            let failed = checks.iter().filter(|check| !check.ok);
            let reasons = failed.map(|check| format!("{}: {}", check.name, check.detail));
            let reasons = reasons.collect();
            let clock = self.run.tick();
            self.run.failed_checks.push(FailedCheck { clock, reasons });
            self.run.finished = None;
        }
        self.save()?;
        Ok(FinalCheck {
            ok,
            checks,
            known_defects,
        })
    }

    fn final_checks(&self) -> Result<(Vec<Check>, Vec<String>)> {
        let env = self.env;
        let project = &env.project;
        let mut checks = Vec::new();

        let lint = lint::lint(project, env.config.lint.fail_on)?;
        let findings: Vec<_> = if lint.ok {
            Vec::new()
        } else {
            let findings = lint.findings.iter();
            findings
                .map(|f| format!("{}: {}", f.file, f.message))
                .collect()
        };
        checks.push(Check::new("lint", &findings, "clean"));

        let own = trace::trace(&self.snapshot, project.root(), Some(&self.run.feature))?;
        let own = own.into_report(None);
        let own = if own.outcome() == Outcome::Clean {
            Vec::new()
        } else {
            own.entries()
        };
        checks.push(Check::new("trace of the feature", &own, "clean"));
        let (known, new): (Vec<_>, Vec<_>) = defects(&self.snapshot)?
            .into_iter()
            .partition(|defect| self.run.known_defects.contains(defect));
        let new = if own.is_empty() { new } else { Vec::new() };
        checks.push(Check::new("trace of the project", &new, "no new defects"));

        let policy = env.config.approvals.as_ref();
        if let Some(report) = approval::check(project, project.root(), policy, None)? {
            let problems: Vec<_> = report.problems.iter().map(|p| p.line()).collect();
            checks.push(Check::new("approvals", &problems, "complete"));
        }

        let inputs = configured_inputs(project, &env.config, env.runners)?;
        let snapshot = self.snapshot.with_results(env.runners, &inputs);
        let snapshot = snapshot.declaring(&env.config.scenarios.inputs);
        if inputs.is_empty() {
            let detail = "not checked, since specknit.toml names no test report";
            checks.push(Check::new("verify", &[], detail));
        } else {
            let problems = match verify::verify(&snapshot, project.root()) {
                Ok(report) => {
                    let unverified = report.tags.iter().filter(|tag| !tag.verified);
                    let ids: BTreeSet<_> = unverified.map(|tag| tag.tag.id.clone()).collect();
                    let ids = ids.into_iter().map(|id| format!("{id} has no passed test"));
                    ids.collect()
                }
                Err(error) => vec![error.to_string()],
            };
            checks.push(Check::new("verify", &problems, "all tagged tests passed"));
        }

        let status = feature::status(project, Some(&self.run.feature))?;
        let settings = review_settings(&env.config);
        let scenarios = scenarios::of_feature(&snapshot, &status, settings)?;
        if let Some(report) = scenarios {
            let open = report.scenarios.iter().filter(|scenario| {
                use scenarios::Evidence;
                !matches!(
                    scenario.evidence,
                    Evidence::Passed | Evidence::NotApplicable
                )
            });
            let open: Vec<_> = open
                .map(|s| format!("\"{}\" is not passed", s.name))
                .collect();
            let good = format!("all passed, and {} reviewed by a person", report.reviewed);
            checks.push(Check::new("scenarios", &open, &good));
        }
        Ok((checks, known))
    }
}

impl Report for RoundReport {
    fn text(&self) -> String {
        let mut lines = vec![if self.ok {
            format!("Round {} of the convergence is recorded", self.round)
        } else {
            format!("Round {} of the convergence is not recorded", self.round)
        }];
        for (title, entries) in [
            ("New tasks", &self.added),
            ("Questions for the user", &self.questions),
            ("Problems", &self.problems),
        ] {
            super::report::block(&mut lines, title, entries);
        }
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        Outcome::of(self.ok)
    }
}

impl Report for FinalCheck {
    fn text(&self) -> String {
        let checks = self.checks.iter().map(|check| {
            let mark = if check.ok { "✔" } else { "✘" };
            format!("{mark} {}: {}", check.name, check.detail)
        });
        let mut lines: Vec<String> = checks.collect();
        let title = "Defects from before the start";
        super::report::block(&mut lines, title, &self.known_defects);
        lines.push(if self.ok {
            "The run is complete".to_string()
        } else {
            "The run is not complete".to_string()
        });
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        Outcome::of(self.ok)
    }
}
