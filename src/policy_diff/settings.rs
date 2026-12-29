//! The effective settings of one profile, before and after.
//!
//! What has an order is compared by it. Every other setting that differs is
//! shown as changed, so that a new one cannot be forgotten here.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::report::{Change, Direction};
use crate::adoption::Mode;
use crate::approval::{self, Pattern, Policy as Approvals};
use crate::config::{Config, Evidence, TestReport};
use crate::error::{Error, Result};
use crate::lint::Severity;
use crate::policy::{Exempt, Rule, Strength};
use crate::project::CONFIG_FILE;
use crate::verify::{Coverage, RetryPolicy};
use Direction::{Changed, Strengthened, Weakened};

/// The settings in the JSON of a [`Config`] that have a comparison of their
/// own, or that are none.
const COMPARED: [&str; 28] = [
    "path",
    "profile",
    "lint.fail_on",
    "untraced.strict",
    "gate.require_scenarios",
    "gate.require_edges",
    "gate.require_evaluation",
    "scenarios.require_current_review",
    "scenarios.inputs",
    "impact.documentation",
    "impact.runtime_inputs",
    "impact.global_inputs",
    "policy",
    "verify.reports",
    "verify.evidence",
    "verify.matrix",
    "verify.require_fingerprint",
    "verify.retries",
    "adoption",
    "approvals",
    "coordination.require_signatures",
    "coordination.members",
    "coordination.verifiers",
    "coordination.minimum_enforcement",
    "coordination.enforced_by",
    "coordination.agents",
    "coordination.reviews",
    "export.aliases",
];

pub fn compare(before: &Config, after: &Config) -> Result<Vec<Change>> {
    let mut found = Found {
        changes: Vec::new(),
        after,
    };
    found.levels(before);
    found.lists(before);
    found.exemptions(before);
    found.reports(&before.verify.reports, &after.verify.reports);
    found.matrix(before);
    found.evidence(
        before.verify.evidence.as_ref(),
        after.verify.evidence.as_ref(),
    );
    found.approvals(before.approvals.as_ref(), after.approvals.as_ref());
    found.members(before);
    found.verifiers(before);
    found.reviews(before);
    found.others("", &rest(before)?, &rest(after)?);
    Ok(found.changes)
}

/// The settings without a comparison of their own.
fn rest(config: &Config) -> Result<Value> {
    let mut value = serde_json::to_value(config).map_err(Error::Json)?;
    for setting in COMPARED {
        let (table, key) = setting.rsplit_once('.').unwrap_or(("", setting));
        let table = match table {
            "" => Some(&mut value),
            table => value.get_mut(table),
        };
        if let Some(table) = table.and_then(Value::as_object_mut) {
            table.remove(key);
        }
    }
    Ok(value)
}

struct Found<'a> {
    changes: Vec<Change>,
    after: &'a Config,
}

impl Found<'_> {
    fn add(
        &mut self,
        direction: Direction,
        code: &'static str,
        subject: &str,
        before: Option<String>,
        after: Option<String>,
    ) {
        self.changes.push(Change {
            direction,
            code,
            subject: subject.to_string(),
            before,
            after,
            profiles: vec![self.after.profile],
            file: CONFIG_FILE.to_string(),
            line: None,
        });
    }

    /// `strictness` orders the values.
    fn level<T: PartialEq, O: Ord>(
        &mut self,
        (code, subject): (&'static str, &str),
        [before, after]: [T; 2],
        strictness: impl Fn(&T) -> O,
        show: impl Fn(&T) -> String,
    ) {
        if before == after {
            return;
        }
        let direction = match strictness(&after) < strictness(&before) {
            true => Weakened,
            false => Strengthened,
        };
        self.add(
            direction,
            code,
            subject,
            Some(show(&before)),
            Some(show(&after)),
        );
    }

    fn levels(&mut self, before: &Config) {
        let after = self.after;
        self.level(
            ("lint.fail_on", "lint.fail_on"),
            [before.lint.fail_on, after.lint.fail_on],
            |fail_on| *fail_on == Severity::Warning,
            |fail_on| format!("{fail_on:?}").to_lowercase(),
        );
        for (code, values) in [
            (
                "untraced.strict",
                [before.untraced.strict, after.untraced.strict],
            ),
            (
                "gate.require_scenarios",
                [before.gate.require_scenarios, after.gate.require_scenarios],
            ),
            (
                "gate.require_edges",
                [before.gate.require_edges, after.gate.require_edges],
            ),
            (
                "scenarios.require_current_review",
                [
                    before.scenarios.require_current_review,
                    after.scenarios.require_current_review,
                ],
            ),
            (
                "coordination.require_signatures",
                [
                    before.coordination.require_signatures,
                    after.coordination.require_signatures,
                ],
            ),
            (
                "verify.require_fingerprint",
                [
                    before.verify.require_fingerprint,
                    after.verify.require_fingerprint,
                ],
            ),
        ] {
            self.level((code, code), values, |value| *value, ToString::to_string);
        }
        self.level(
            ("verify.retries", "verify.retries"),
            [before, after].map(|config| config.verify.retries.unwrap_or_default()),
            |retries| {
                let policy = match retries.policy {
                    RetryPolicy::Allow => 0,
                    RetryPolicy::Threshold => 1,
                    RetryPolicy::Fail => 2,
                };
                (policy, Reverse(retries.max_flaky_percent))
            },
            |retries| match retries.max_flaky_percent {
                Some(max) => format!("{}, at most {max}%", retries.policy.as_str()),
                None => retries.policy.as_str().to_string(),
            },
        );
        self.level(
            ("adoption.mode", "adoption.mode"),
            [before.adoption, after.adoption],
            |mode| match mode {
                None => 0,
                Some(Mode::New) => 1,
                Some(Mode::NewAndChanged) => 2,
            },
            |mode| mode.map_or("off", Mode::as_str).to_string(),
        );
        // [impl:integration/fr-003#1]
        let code = "coordination.minimum_enforcement";
        self.level(
            (code, code),
            [before, after].map(|config| config.coordination.minimum_enforcement),
            |level| *level,
            |level| level.as_str().to_string(),
        );
        // A hook can be seen from outside, and the rights on a forge cannot.
        let code = "coordination.enforced_by";
        self.level(
            (code, code),
            [before, after].map(|config| config.coordination.enforced_by),
            |by| Reverse(*by),
            |by| by.as_str().to_string(),
        );
        for rule in Rule::ALL {
            let values = [before.policy.strength(rule), after.policy.strength(rule)];
            let [old, new] = values.map(Strength::as_str);
            if values[0] == values[1] {
                continue;
            }
            let direction = match values[1] < values[0] {
                true => Weakened,
                false => Strengthened,
            };
            let subject = format!("policy.{}", rule.as_str());
            let (old, new) = (old.to_string(), new.to_string());
            self.add(direction, "policy.rule", &subject, Some(old), Some(new));
        }
    }

    /// The entries that only one of the sides has.
    fn list(
        &mut self,
        code: &'static str,
        subject: &str,
        [before, after]: [BTreeSet<String>; 2],
        removed: Direction,
        added: Direction,
    ) {
        for entry in before.difference(&after) {
            self.add(removed, code, subject, Some(entry.clone()), None);
        }
        for entry in after.difference(&before) {
            self.add(added, code, subject, None, Some(entry.clone()));
        }
    }

    fn lists(&mut self, before: &Config) {
        let after = self.after;
        let (old, new) = (&before.impact, &after.impact);
        for (code, sides, removed, added) in [
            (
                "gate.require_evaluation",
                [
                    &before.gate.require_evaluation,
                    &after.gate.require_evaluation,
                ],
                Weakened,
                Strengthened,
            ),
            // A document affects nothing.
            (
                "impact.documentation",
                [&old.documentation, &new.documentation],
                Strengthened,
                Weakened,
            ),
            // It affects its package, which is more or less than before.
            (
                "impact.runtime_inputs",
                [&old.runtime_inputs, &new.runtime_inputs],
                Changed,
                Changed,
            ),
            (
                "impact.global_inputs",
                [&old.global_inputs, &new.global_inputs],
                Weakened,
                Strengthened,
            ),
        ] {
            self.list(code, code, sides.map(|list| quoted(list)), removed, added);
        }
        let inputs = [before, after].map(|config| {
            let pairs = config.scenarios.inputs.iter().flat_map(|input| {
                let of = input.of.iter();
                of.flat_map(|of| {
                    let paths = input.paths.iter();
                    paths.map(move |path| format!("`{}` of `{}`", path.as_str(), of.as_str()))
                })
            });
            pairs.collect()
        });
        let code = "scenarios.inputs";
        self.list(code, code, inputs, Weakened, Strengthened);

        let code = "export.aliases";
        let aliases = [before, after].map(|config| &config.export.aliases);
        match aliases {
            [Some(old), Some(new)] => {
                let sides = [old, new].map(|list| list.iter().map(|a| format!("`{a}`")).collect());
                self.list(code, code, sides, Weakened, Strengthened);
            }
            // Without a list, nothing can be exported.
            [None, Some(new)] => self.add(Changed, code, code, None, Some(format!("{new:?}"))),
            [Some(old), None] => self.add(Changed, code, code, Some(format!("{old:?}")), None),
            [None, None] => {}
        }
    }

    fn exemptions(&mut self, before: &Config) {
        let of = |config: &Config| -> BTreeMap<(String, Exempt), Option<String>> {
            let list = config.policy.exemptions.iter();
            list.map(|e| ((e.requirement.clone(), e.check), e.reason.clone()))
                .collect()
        };
        let (old, new) = (of(before), of(self.after));
        let name = |(requirement, check): &(String, Exempt)| {
            format!("`{requirement}` from {}", check.as_str())
        };
        let code = "policy.exemptions";
        for (entry, reason) in &new {
            match old.get(entry) {
                None => self.add(Weakened, code, code, None, Some(name(entry))),
                Some(before) if before != reason => {
                    let subject = format!("{code}: the reason for {}", name(entry));
                    let shown = |reason: &Option<String>| match reason {
                        Some(reason) => format!("\"{reason}\""),
                        None => "none".to_string(),
                    };
                    let (before, after) = (Some(shown(before)), Some(shown(reason)));
                    self.add(Changed, "policy.exemption_reason", &subject, before, after);
                }
                Some(_) => {}
            }
        }
        for entry in old.keys().filter(|entry| !new.contains_key(entry)) {
            self.add(Strengthened, code, code, Some(name(entry)), None);
        }
    }

    fn reports(&mut self, before: &[TestReport], after: &[TestReport]) {
        let code = "verify.reports";
        if before.is_empty() && !after.is_empty() {
            let names: Vec<String> = after.iter().map(name).collect();
            let default = Some("the default reports".to_string());
            return self.add(Changed, code, code, default, Some(names.join(", ")));
        }
        let mut new: Vec<&TestReport> = after.iter().collect();
        for old in before {
            // The same one first, because two can have the same name.
            let at = new.iter().position(|new| *new == old);
            let at = at.or_else(|| new.iter().position(|new| name(new) == name(old)));
            let Some(at) = at else {
                self.add(Weakened, code, code, Some(name(old)), None);
                continue;
            };
            let new = new.remove(at);
            let subject = format!("{code}: {}", name(old));
            let projects = [old, new].map(|report| {
                let projects = report.projects.iter();
                projects.map(|name| format!("the project `{name}`"))
            });
            let projects = projects.map(Iterator::collect);
            let list = "verify.reports.projects";
            self.list(list, &subject, projects, Weakened, Strengthened);
            self.level(
                ("verify.reports.coverage", &format!("{subject}: coverage")),
                [old.coverage, new.coverage],
                |coverage| *coverage == Coverage::AllApplicableProjects,
                |coverage| match coverage {
                    Coverage::Listed => "only the features in `verify.matrix`".to_string(),
                    Coverage::AllApplicableProjects => "all-applicable-projects".to_string(),
                },
            );
            if old.shards != new.shards {
                let direction = match new.shards < old.shards {
                    true => Weakened,
                    false => Strengthened,
                };
                let [before, after] = [old, new].map(|report| match report.shards {
                    Some(shards) => shards.to_string(),
                    None => "any number".to_string(),
                });
                let subject = format!("{subject}: shards");
                let code = "verify.reports.shards";
                self.add(direction, code, &subject, Some(before), Some(after));
            }
            // It says how a report is made, and not what counts.
            if old.task != new.task {
                let subject = format!("{subject}: task");
                let (before, after) = (old.task.clone(), new.task.clone());
                self.add(Changed, "verify.reports.task", &subject, before, after);
            }
            // Another file counts as the proof from now on, whatever is in it.
            for (key, before, after, default) in [
                ("runner", Some(&old.runner), Some(&new.runner), ""),
                (
                    "results",
                    old.results.as_ref(),
                    new.results.as_ref(),
                    "the default place",
                ),
                (
                    "root",
                    old.root.as_ref(),
                    new.root.as_ref(),
                    "the root of the project",
                ),
            ] {
                if before != after {
                    let subject = format!("{subject}: {key}");
                    let code = "verify.reports.place";
                    let sides = [before, after];
                    let [before, after] =
                        sides.map(|side| Some(side.map_or(default, String::as_str).to_string()));
                    self.add(Weakened, code, &subject, before, after);
                }
            }
        }
        for new in new {
            self.add(Strengthened, code, code, None, Some(name(new)));
        }
    }

    /// The projects in which the tests of a feature have to pass. Without an
    /// entry, they are those that a report demands of every test.
    fn matrix(&mut self, before: &Config) {
        let sides = [before, self.after].map(|config| {
            let reports = config.verify.reports.iter();
            let all = reports.filter(|report| report.coverage == Coverage::AllApplicableProjects);
            let all: BTreeSet<&String> = all.flat_map(|report| &report.projects).collect();
            let entries = config.verify.matrix.iter().flat_map(|entry| {
                let features = entry.features.iter();
                features.map(move |feature| (feature, entry))
            });
            (all, entries.collect::<BTreeMap<_, _>>())
        });
        let features: BTreeSet<&String> = sides
            .iter()
            .flat_map(|(_, of)| of.keys())
            .copied()
            .collect();
        for feature in features {
            let entries = [0, 1].map(|side| sides[side].1.get(feature));
            let projects = [0, 1].map(|side| {
                let projects: BTreeSet<&String> = match entries[side] {
                    Some(entry) => entry.projects.iter().collect(),
                    None => sides[side].0.clone(),
                };
                let projects = projects.iter();
                projects
                    .map(|name| format!("the project `{name}`"))
                    .collect()
            });
            let code = "verify.matrix";
            let subject = format!("{code}: `{feature}`");
            self.list(code, &subject, projects, Weakened, Strengthened);
            if let [Some(old), Some(new)] = entries
                && old.reason != new.reason
            {
                let subject = format!("{subject}: reason");
                let (old, new) = (old.reason.clone(), new.reason.clone());
                self.add(Changed, "verify.matrix.reason", &subject, old, new);
            }
        }
    }

    fn evidence(&mut self, before: Option<&Evidence>, after: Option<&Evidence>) {
        let code = "verify.evidence";
        let path = |side: Option<&Evidence>| side.and_then(|evidence| evidence.path.clone());
        let least = |side: Option<&Evidence>| side.and_then(|evidence| evidence.min_hit_percent);
        let direction = match (path(before), path(after)) {
            (None, Some(_)) => Strengthened,
            // It is gone, or another file counts as the proof.
            _ => Weakened,
        };
        if path(before) != path(after) {
            self.add(direction, code, code, path(before), path(after));
        }
        let code = "verify.evidence.min_hit_percent";
        self.level(
            (code, code),
            [least(before), least(after)],
            |least| *least,
            |least| least.map_or("none".to_string(), |least| least.to_string()),
        );
    }

    // [impl:policy-diff/fr-001-approvals#6]
    fn approvals(&mut self, before: Option<&Approvals>, after: Option<&Approvals>) {
        let code = "approvals.enabled";
        let (old, new) = match (before, after) {
            (Some(old), Some(new)) => (old, new),
            (None, None) => return,
            (before, _) => {
                let direction = match before {
                    Some(_) => Weakened,
                    None => Strengthened,
                };
                let states = [before, after].map(|side| Some(side.is_some().to_string()));
                let [before, after] = states;
                return self.add(direction, code, code, before, after);
            }
        };
        self.rules([old, new]);
        let code = "approvals.keys";
        let names: BTreeSet<&String> = old.keys.keys().chain(new.keys.keys()).collect();
        for name in names {
            let (before, after) = (old.keys.get(name), new.keys.get(name));
            if before != after {
                // Another key can sign from now on.
                let direction = match (before, after) {
                    (Some(_), Some(_)) => Weakened,
                    _ => Changed,
                };
                let subject = format!("{code}: `{name}`");
                self.add(direction, code, &subject, before.cloned(), after.cloned());
            }
        }
        if old.project != new.project {
            let (before, after) = (Some(old.project.clone()), Some(new.project.clone()));
            let code = "approvals.project";
            self.add(Changed, code, code, before, after);
        }
    }

    // [impl:claims/fr-009-weaker#1]
    fn members(&mut self, before: &Config) {
        let (old, new) = (
            &before.coordination.members,
            &self.after.coordination.members,
        );
        let names: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
        for name in names {
            let (before, after) = (old.get(name), new.get(name));
            if before == after {
                continue;
            }
            // Another key can sign for the same person from now on.
            let is_new = |key: &String| !before.is_some_and(|keys| keys.contains(key));
            let direction = match (before, after) {
                (Some(_), Some(after)) if after.iter().any(is_new) => Weakened,
                _ => Changed,
            };
            let code = "coordination.members";
            let shown = |keys: Option<&Vec<String>>| keys.map(|keys| keys.join(", "));
            let (before, after) = (shown(before), shown(after));
            self.add(direction, code, &format!("{code}: `{name}`"), before, after);
        }
    }

    // [impl:integration/fr-003-verifiers#1]
    /// Each new key can attest work from now on, also that of a new verifier.
    fn verifiers(&mut self, before: &Config) {
        let sides = [before, self.after].map(|config| {
            let verifiers = config.coordination.verifiers.iter();
            let keys = verifiers.flat_map(|(name, keys)| {
                keys.iter().map(move |key| format!("`{name}` with {key}"))
            });
            keys.collect()
        });
        let code = "coordination.verifiers";
        self.list(code, code, sides, Strengthened, Weakened);
    }

    // [impl:change-review/fr-002#1]
    /// No path is in two rules, so each has its own reviewers.
    fn reviews(&mut self, before: &Config) {
        let agents = [before, self.after].map(|config| {
            let agents = config.coordination.agents.iter();
            agents.map(|name| format!("`{name}`")).collect()
        });
        let code = "coordination.agents";
        self.list(code, code, agents, Weakened, Strengthened);
        let after = self.after;
        let [old, new] = [before, after].map(|config| {
            let rules = config.coordination.reviews.iter().flat_map(|rule| {
                let paths = rule.paths.iter();
                paths.map(move |path| (format!("`{}`", path.as_str()), rule))
            });
            rules.collect::<BTreeMap<_, _>>()
        });
        let paths = [&old, &new].map(|rules| rules.keys().cloned().collect());
        let code = "coordination.reviews";
        self.list(code, code, paths, Weakened, Strengthened);
        for (path, old) in &old {
            let Some(new) = new.get(path) else {
                continue;
            };
            let subject = format!("{code}: {path}");
            let names = [old, new].map(|rule| {
                let names = rule.reviewers.iter();
                names.map(|name| format!("the reviewer `{name}`")).collect()
            });
            let code = "coordination.reviews.reviewers";
            self.list(code, &subject, names, Strengthened, Weakened);
            self.level(
                (
                    "coordination.reviews.require_person",
                    &format!("{subject}: require_person"),
                ),
                [old.require_person, new.require_person],
                |value| *value,
                ToString::to_string,
            );
        }
    }

    /// Rules overlap, and everybody counts whose rule fits a path. So what counts
    /// is who may approve which paths, and not how the rules are written.
    fn rules(&mut self, sides: [&Approvals; 2]) {
        let [old, new] = sides;
        let signers = |policy: &Approvals, name: &str| -> Vec<Pattern> {
            let rules = policy.rules.iter();
            let rules = rules.filter(|rule| rule.signers.iter().any(|signer| signer == name));
            rules.flat_map(|rule| rule.paths.clone()).collect()
        };
        for (this, other, loses, gains) in [
            (old, new, Weakened, Strengthened),
            (new, old, Strengthened, Weakened),
        ] {
            // What only one side has: a path less, or a signer less.
            let sides = |entry: String| match loses {
                Weakened => [Some(entry), None],
                _ => [None, Some(entry)],
            };
            let protected: Vec<&Pattern> = other.patterns().collect();
            let mut known = BTreeSet::new();
            for pattern in this.patterns() {
                if known.insert(pattern.as_str())
                    && approval::has_path(pattern, &[pattern], &protected)
                {
                    let [before, after] = sides(format!("`{}`", pattern.as_str()));
                    let code = "approvals.rules";
                    self.add(loses, code, code, before, after);
                }
            }
            let names: BTreeSet<&String> =
                this.rules.iter().flat_map(|rule| &rule.signers).collect();
            for name in names {
                let elsewhere = signers(other, name);
                let elsewhere: Vec<&Pattern> = elsewhere.iter().collect();
                let own: BTreeMap<String, Pattern> = signers(this, name)
                    .into_iter()
                    .map(|pattern| (pattern.as_str().to_string(), pattern))
                    .collect();
                for (text, pattern) in own {
                    // Without a rule on the other side, the path is all that is new.
                    if approval::has_path(&pattern, &protected, &elsewhere) {
                        let [before, after] = sides(format!("the signer `{name}`"));
                        let subject = format!("approvals.rules: `{text}`");
                        self.add(gains, "approvals.signers", &subject, before, after);
                    }
                }
            }
        }
    }

    /// Whatever else is different.
    fn others(&mut self, path: &str, before: &Value, after: &Value) {
        if before == after {
            return;
        }
        let none = serde_json::Map::new();
        let table = |value: &Value| match value {
            Value::Object(table) => Some(table.clone()),
            // A table with defaults only is left out.
            Value::Null => Some(none.clone()),
            _ => None,
        };
        let is_table = before.is_object() || after.is_object();
        let (Some(old), Some(new), true) = (table(before), table(after), is_table) else {
            let shown = |value: &Value| (!value.is_null()).then(|| value.to_string());
            return self.add(Changed, "setting", path, shown(before), shown(after));
        };
        let keys: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
        for key in keys {
            let value = |table: &serde_json::Map<String, Value>| {
                table.get(key).cloned().unwrap_or(Value::Null)
            };
            let dot = if path.is_empty() { "" } else { "." };
            self.others(&format!("{path}{dot}{key}"), &value(&old), &value(&new));
        }
    }
}

fn quoted(patterns: &[Pattern]) -> BTreeSet<String> {
    let patterns = patterns.iter();
    patterns.map(|p| format!("`{}`", p.as_str())).collect()
}

/// How people tell the reports apart.
fn name(report: &TestReport) -> String {
    match (&report.source, &report.root) {
        (Some(source), _) => format!("the source `{source}`"),
        (None, Some(root)) => format!("the results of {} in `{root}`", report.runner),
        (None, None) => format!("the results of {}", report.runner),
    }
}
