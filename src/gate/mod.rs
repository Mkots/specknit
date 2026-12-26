//! `specknit gate`: one verdict from the links, the results, the scenarios, the
//! edge cases and the reviews.
//!
//! The evaluators are those of the other commands, and nothing here has a
//! second opinion about them. They share what was read of the project, so the
//! gate only turns their answers into findings. It writes nothing and runs
//! nothing.
//!
//! `evidence` says what is known about a requirement, whatever the policy demands,
//! `scope` says which requirements count, `findings` translates, `obligations`
//! holds the policy against the result, `adoption` excuses what is recorded,
//! `removed` asks what became of requirements that are gone, and `report` has the
//! verdict.

mod adoption;
mod evidence;
mod findings;
mod obligations;
mod removed;
mod report;
mod scope;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

use crate::affected;
use crate::approval;
use crate::config::{self, Config, Profile};
use crate::edges;
use crate::error::Result;
use crate::feature::{self, FeatureReport};
use crate::inputs::{Doubt, Inputs};
use crate::lifecycle::Records;
use crate::policy::{Rule, Strength};
use crate::policy_diff;
use crate::review;
use crate::revision;
use crate::scenarios::{self, Evidence, Settings};
use crate::snapshot::Snapshot;
use crate::trace::Requirement;
use crate::verify::{
    self, InspectedReport, InspectedTag, ReportState, TagReport, TestCounts, execution,
};
use adoption::Recorded;
pub use evidence::{Evidence as Known, Proof, Proven};
use findings::Results;
use obligations::Seen;
pub(crate) use obligations::shown_as;
pub use removed::Removed;
pub use report::{Check, Checked, Compared, Evaluated, Finding, GateReport, Kind, State, Work};
use scope::Part;
pub use scope::Scope;

/// What to evaluate, and with which settings.
pub struct Request<'a> {
    /// The project with the results of its tests.
    pub snapshot: &'a Snapshot<'a>,
    /// Where the project was looked for.
    pub cwd: &'a Path,
    pub config: &'a Config,
    /// Set if what the tests executed counts as well.
    pub execution: Option<execution::Settings>,
    pub trusted_base: Option<&'a str>,
    /// Set to evaluate only what changed since can affect.
    pub base: Option<&'a str>,
    /// What the requirements and their texts are compared with. By default `base`.
    pub revision_base: Option<&'a str>,
}

// [impl:gate/fr-001#1]
/// Evaluate the project. What cannot be evaluated is a finding too, so there is
/// always a report.
pub fn gate(request: &Request) -> GateReport {
    evaluate(request).unwrap_or_else(|error| {
        let report = GateReport::failed(request.config.profile, request.base, &error);
        report.with_policy(&request.config.policy, Vec::new(), Vec::new())
    })
}

/// An error means that not even the links are known.
fn evaluate(request: &Request) -> Result<GateReport> {
    let snapshot = request.snapshot;
    let part = match request.base {
        Some(base) => scope::since(request, base)?,
        None => Part {
            scope: Scope::full(),
            selected: None,
            changed_files: Vec::new(),
            compared: None,
        },
    };
    let (scope, mut selection) = (part.scope, part.selected);
    let limited = match &selection {
        Some(selection) => {
            let ids = selection.keys().cloned().collect();
            Some(snapshot.limited_to(affected::test_files(snapshot, &ids)?))
        }
        None => None,
    };
    let snapshot = limited.as_ref().unwrap_or(snapshot);
    let traced = snapshot.traced()?;
    let requirements = snapshot.requirements()?;
    let all = requirements.items.iter().enumerate();
    let all = all.filter(|(index, _)| !requirements.graph.is_design(*index));
    let all: Vec<&Requirement> = all.map(|(_, item)| item).collect();
    // [impl:affected/fr-004#1]
    let selected = all.iter().copied();
    let selected = selected.filter(|item| {
        let selection = selection.as_ref();
        selection.is_none_or(|selection| selection.contains_key(&item.id))
    });
    let selected: Vec<&Requirement> = selected.collect();

    let mut gate = Gate {
        request,
        snapshot,
        ids: selected.iter().map(|item| item.id.clone()).collect(),
        selected,
        results: Results::default(),
        seen: Seen::default(),
        tests: TestCounts::default(),
    };
    for item in &gate.selected {
        gate.results.select(&item.id);
        gate.results.mark(&item.id, Check::Trace, State::Pass, None);
    }
    gate.results.trace(&traced.defects);
    if gate.selected.is_empty() {
        let required = &request.config.gate.require_evaluation;
        if let Some(finding) = scope::refuse_empty(&part.changed_files, required) {
            gate.results.add(finding, None);
        }
    }
    gate.approvals();
    gate.weakened();
    let reports = gate.tests()?;
    gate.features()?;
    let ids = gate.ids.iter();
    let known = ids.map(|id| (id.clone(), Known::of(id, &gate.results, &gate.seen)));
    let mut evidence: BTreeMap<String, Known> = known.collect();
    let (compared, removed) = gate.compare(part.compared);
    let policy = &request.config.policy;
    let known: BTreeSet<String> = all.iter().map(|item| item.id.clone()).collect();
    let mode = request.config.adoption;
    let (mut recorded, closed) = Recorded::load(snapshot, mode, &mut gate.results);
    let exemptions = obligations::apply(
        policy,
        &gate.selected,
        &known,
        &gate.seen,
        &mut recorded,
        &mut gate.results,
    );
    recorded.closed(closed, policy, &known, &gate.ids, &mut gate.results);
    let Gate {
        selected,
        results,
        tests,
        ..
    } = gate;
    let Results {
        mut states,
        mut findings,
        mut warnings,
    } = results;
    sort(&mut findings, &all);
    sort(&mut warnings, &all);
    let evaluated = selected.into_iter().filter_map(|item| {
        Some(Evaluated {
            evidence: evidence.remove(&item.id)?,
            checks: states.remove(&item.id)?,
            id: item.id.clone(),
            title: item.title.clone(),
            file: item.file.clone(),
            line: item.line,
            selected_by: selection
                .as_mut()
                .and_then(|selection| selection.remove(&item.id))
                .unwrap_or_default(),
        })
    });
    let evaluated: Vec<Evaluated> = evaluated.collect();
    Ok(GateReport::new(
        request.config.profile,
        scope,
        distinct(&all),
        Work {
            reports,
            files: snapshot.parsed(),
            tests,
        },
        evaluated,
        findings,
    )
    .with_policy(policy, exemptions, warnings)
    .comparing(compared, removed))
}

/// Requirements by ID, because one can be defined twice.
fn distinct(all: &[&Requirement]) -> usize {
    let ids: BTreeSet<&str> = all.iter().map(|item| item.id.as_str()).collect();
    ids.len()
}

/// In the order of the requirements, and those of the project last.
fn sort(findings: &mut [Finding], all: &[&Requirement]) {
    // The first one counts if an ID is defined twice.
    let positions = all.iter().enumerate().rev();
    let positions: HashMap<&str, usize> =
        positions.map(|(at, item)| (item.id.as_str(), at)).collect();
    findings.sort_by_cached_key(|finding| {
        let id = finding.requirement.as_ref();
        let position = id.and_then(|id| positions.get(id.as_str()).copied());
        (
            position.unwrap_or(all.len()),
            finding.check,
            finding.file.clone(),
            finding.line,
            finding.code.clone(),
            finding.message.clone(),
        )
    });
}

struct Gate<'a> {
    request: &'a Request<'a>,
    /// That of the request, or only the part of it that counts.
    snapshot: &'a Snapshot<'a>,
    /// What is evaluated.
    selected: Vec<&'a Requirement>,
    ids: BTreeSet<String>,
    results: Results,
    seen: Seen,
    tests: TestCounts,
}

impl Gate<'_> {
    fn approvals(&mut self) {
        let Request {
            cwd,
            config,
            trusted_base,
            ..
        } = self.request;
        let project = &self.snapshot.project;
        let policy = config.approvals.as_ref();
        let trusted = trusted_base.map(config::trusted);
        match approval::check(project, cwd, policy, trusted) {
            Ok(report) => {
                for problem in report.iter().flat_map(|report| &report.problems) {
                    let finding = Finding::new(
                        "approval.missing",
                        Check::Trace,
                        format!("not approved: {}", problem.reason),
                    );
                    self.results.add(finding.at(&problem.path, None), None);
                }
            }
            Err(error) => {
                let finding = Finding::error("approval.unusable", Check::Trace, &error);
                self.results.add(finding, None);
            }
        }
    }

    // [impl:policy-diff/fr-005#1]
    /// What makes the checks weaker than those of the trusted base. The policy
    /// there counts as well, so a change cannot switch this off.
    fn weakened(&mut self) {
        let rule = Rule::RequireApprovedPolicy;
        let Request {
            cwd,
            config,
            trusted_base,
            ..
        } = self.request;
        let project = &self.snapshot.project;
        let own = config.policy.strength(rule);
        let Some(revision) = trusted_base else {
            let mut finding = Finding::new(
                "policy.no_base",
                Check::Trace,
                "the policy asks whether the checks became weaker, and there is nothing to compare \
                 with; name a protected revision with --trusted-base",
            );
            finding.kind = Kind::Error;
            // Only a check that others rely on has to be complete.
            let strength = match config.profile {
                Profile::Ci => own,
                Profile::Local => own.min(Strength::Warning),
            };
            return self.results.demand(finding, strength, "unknown");
        };
        // The approvals have the finding if the revision itself is the problem.
        let Ok(base) = policy_diff::Base::load(project, cwd, revision) else {
            return;
        };
        let compare = || -> Result<_> {
            let trusted = base.config(config.profile)?;
            let strength = trusted.policy.strength(rule).max(own);
            if strength == Strength::Off {
                return Ok(None);
            }
            Ok(Some((strength, trusted.approvals, base.diff()?)))
        };
        let (strength, approvals, diff) = match compare() {
            Ok(Some(found)) => found,
            Ok(None) => return,
            Err(error) => {
                let finding = Finding::error("policy.unusable", Check::Trace, &error);
                return self.results.add(finding, None);
            }
        };
        for change in &diff.weakened {
            let file = &change.file;
            // [impl:policy-diff/fr-006#1]
            let signer = match &approvals {
                Some(policy) => approval::signer(project, policy, file),
                None => Ok(Err(format!(
                    "a maintainer has to confirm that, because {revision} has no approvals"
                ))),
            };
            let reason = match signer {
                Ok(Ok(_)) => continue,
                Ok(Err(reason)) => reason,
                Err(error) => error.to_string(),
            };
            let mut finding =
                Finding::new("policy.weakened", Check::Trace, change.text()).at(file, change.line);
            finding.notes.push(reason);
            self.results.demand(finding, strength, "weakened");
        }
    }

    // [impl:revision/fr-003#1]
    // [impl:lifecycle/fr-010#1]
    /// Compare the requirements with a base, as far as the policy asks for that.
    /// Returns the revision, and what was removed since. `known` is the
    /// comparison with the base of the request.
    fn compare(&mut self, known: Option<review::Compared>) -> (Compared, Option<Vec<Removed>>) {
        let Request {
            config,
            revision_base,
            base,
            ..
        } = self.request;
        let policy = &config.policy;
        let texts = policy.strength(Rule::RequireRevisionOnChange);
        let rule = Rule::RequireRemovalRecord;
        // Only a check that others rely on has to be complete.
        let removals = match config.profile {
            Profile::Ci => policy.strength(rule),
            Profile::Local => policy.strength(rule).min(Strength::Warning),
        };
        // A project that never chose the rule need not have a base.
        let unknown = match policy.is_chosen(rule) {
            true => removals,
            false => removals.min(Strength::Warning),
        };
        if texts.max(removals) == Strength::Off {
            return (Compared::NotAsked, None);
        }
        let Some(revision) = revision_base.or(*base) else {
            // The report says so in any case.
            if config.profile == Profile::Ci {
                self.without_base(texts, unknown);
            }
            return (Compared::WithoutBase, None);
        };
        let with = Compared::With(revision.to_string());
        let compared = match known.filter(|_| *base == Some(revision)) {
            Some(compared) => Ok(compared),
            None => revision::compare(self.snapshot, revision),
        };
        let compared = match compared {
            Ok(compared) => compared,
            Err(error) => {
                // One finding is enough, unless the other rule demands more.
                let unusable = |code: &str| Finding::error(code, Check::Trace, &error);
                let finding = unusable("revision.unusable");
                self.results.demand(finding, texts, "unknown");
                if unknown > texts {
                    let finding = unusable("removed.unusable");
                    self.results.demand(finding, unknown, "unknown");
                }
                return (with, None);
            }
        };
        if texts != Strength::Off {
            self.changed_texts(&compared, texts);
        }
        let removed = match removals {
            Strength::Off => None,
            _ => self.removed(&compared, removals),
        };
        (with, removed)
    }

    /// A demanded rule cannot be checked without a base.
    fn without_base(&mut self, texts: Strength, removals: Strength) {
        let (code, rule) = if texts == Strength::Error {
            (
                "revision.no_base",
                "the policy demands a new revision for a changed text",
            )
        } else if removals == Strength::Error {
            (
                "removed.no_base",
                "the policy demands a record for a removed requirement",
            )
        } else {
            return;
        };
        let message = format!(
            "{rule}, and there is nothing to compare with; name a revision with --revision-base"
        );
        let mut finding = Finding::new(code, Check::Trace, message);
        finding.kind = Kind::Error;
        self.results.add(finding, None);
    }

    /// Texts that changed without a new revision.
    fn changed_texts(&mut self, compared: &review::Compared, strength: Strength) {
        match revision::of(self.snapshot, compared) {
            Ok(report) => {
                for change in report.unraised {
                    let mut finding = Finding::new(
                        "revision.unchanged",
                        Check::Trace,
                        "the text changed, and the revision did not",
                    )
                    .at(&change.file, Some(change.line))
                    .about(Some(&change.id));
                    finding.notes = change.diff;
                    finding.notes.push(revision::ADVICE.to_string());
                    self.results.demand(finding, strength, "text_changed");
                }
            }
            Err(error) => {
                let finding = Finding::error("revision.unusable", Check::Trace, &error);
                self.results.demand(finding, strength, "unknown");
            }
        }
    }

    /// Requirements that are gone, or `None` if nobody knows. A file with records
    /// that cannot be read is an error in any case.
    fn removed(&mut self, compared: &review::Compared, strength: Strength) -> Option<Vec<Removed>> {
        let sides = compared.before.requirements();
        let sides = sides.and_then(|before| Ok((before, self.snapshot.requirements()?)));
        let found = sides.and_then(|(before, now)| {
            let removed = removed::since(&before.items, &now.items);
            Ok((removed, &now.items, Records::load(&self.snapshot.project)?))
        });
        let (mut removed, now, records) = match found {
            Ok(found) => found,
            Err(error) => {
                let finding = Finding::error("removed.unusable", Check::Trace, &error);
                self.results.add(finding, None);
                return None;
            }
        };
        for item in &mut removed {
            if let Some(finding) = item.explain(&records, now) {
                self.results.demand(finding, strength, "removed");
            }
        }
        Some(removed)
    }

    /// The number of reports that were read.
    fn tests(&mut self) -> Result<usize> {
        let inspection = self.snapshot.inspection()?;
        let tags_of = |item: &Requirement| -> Vec<&InspectedTag> {
            let links = item.links.iter().filter(|link| link.is_test());
            links.filter_map(|link| inspection.of_link(link)).collect()
        };
        let selected: Vec<_> = self
            .selected
            .iter()
            .map(|item| (*item, tags_of(item)))
            .collect();
        let files: BTreeSet<&str> = selected
            .iter()
            .flat_map(|(_, tags)| tags.iter().map(|found| found.tag.file.as_str()))
            .collect();
        let around = files.iter().flat_map(|file| Path::new(file).ancestors());
        let around: HashSet<&Path> = around.collect();
        let is_about = |report: &&InspectedReport| around.contains(Path::new(&report.root));
        let unusable: Vec<&InspectedReport> = inspection
            .reports
            .iter()
            .filter(|report| report.state == ReportState::Unusable)
            .collect();
        let configured = !self.request.config.verify.reports.is_empty();
        // One broken file can be in the way of several configured reports.
        let mut known = BTreeSet::new();
        for report in &unusable {
            let reason = report.reason.clone().unwrap_or_default();
            if (!is_about(report) && !configured) || !known.insert(reason.clone()) {
                continue;
            }
            let error = crate::error::Error::usage(reason);
            let mut finding = Finding::error("reports.unusable", Check::Tests, &error);
            finding.file.clone_from(&report.results);
            self.results.add(finding, None);
        }
        let none = inspection.reports.is_empty() && !files.is_empty();
        if none {
            let mut finding = Finding::new(
                "reports.missing",
                Check::Tests,
                "there are tagged tests, and no report of a test run",
            );
            finding.kind = Kind::Error;
            let runners = self.snapshot.runners.iter();
            finding
                .notes
                .extend(runners.map(|runner| runner.hint().to_string()));
            self.results.add(finding, None);
        }
        if let Some(reason) = &inspection.mixed {
            let error = crate::error::Error::usage(reason.clone());
            let finding = Finding::error("reports.mixed_runs", Check::Tests, &error);
            self.results.add(finding, None);
        }
        for report in inspection.reports.iter().filter(is_about) {
            for problem in &report.problems {
                let mut finding = Finding::new("tests.partial_run", Check::Tests, problem);
                finding.file.clone_from(&report.results);
                self.results.add(finding, None);
            }
        }
        if let Some(retries) = &inspection.retries
            && let Some((code, message)) = retries.problem()
        {
            let finding = Finding::new(code, Check::Tests, message);
            self.results.add(finding, None);
        }
        let tests = selected.iter().flat_map(|(_, tags)| tags.iter());
        self.tests = TestCounts::of(tests.flat_map(|found| &found.tests));
        for report in inspection.reports.iter().filter(is_about) {
            if let Some(warning) = &report.warning {
                let mut finding = Finding::new("reports.not_fingerprinted", Check::Tests, warning);
                finding.kind = Kind::Warning;
                finding.file.clone_from(&report.results);
                self.results.warnings.push(finding);
            }
        }
        let is_lost = |found: &InspectedTag| {
            let file = Path::new(&found.tag.file);
            none || unusable.iter().any(|report| file.starts_with(&report.root))
        };
        let is_old = |found: &InspectedTag| {
            let file = Path::new(&found.tag.file);
            let mut reports = inspection.reports.iter();
            let report = reports.find(|report| {
                report.state == ReportState::Outdated && file.starts_with(&report.root)
            });
            report
                .filter(|_| found.state == verify::TestState::Outdated)
                .and_then(|report| report.reason.clone())
        };
        let linked = selected.iter().flat_map(|(_, tags)| tags.iter().copied());
        let relied_on = self.relied_on(linked.clone())?;
        for (item, tags) in &selected {
            let places = tags
                .iter()
                .map(|found| (found.tag.file.as_str(), found.tag.line));
            let doubts = places.flat_map(|place| relied_on[&place].doubts.iter().map(Doubt::text));
            let doubts: BTreeSet<String> = doubts.collect();
            if !doubts.is_empty() {
                self.seen.doubts.insert(item.id.clone(), doubts);
            }
        }
        let passed = linked.filter(|found| found.state == verify::TestState::Passed);
        let too_old = self.older_than_inputs(passed, &relied_on)?;
        for (item, tags) in &selected {
            self.results.tests(item, tags, is_lost, |found| {
                let place = (found.tag.file.as_str(), found.tag.line);
                is_old(found).or_else(|| too_old.get(&place).cloned())
            });
        }
        self.execution(selected.iter().flat_map(|(_, tags)| tags.iter().copied()));
        let read = inspection.reports.iter();
        let read = read.filter(|report| report.state != ReportState::Unusable);
        Ok(read.count())
    }

    /// What each test relies on, by the place of its tag.
    fn relied_on<'t>(
        &self,
        tags: impl Iterator<Item = &'t InspectedTag>,
    ) -> Result<BTreeMap<(&'t str, usize), Inputs>> {
        let files = self.snapshot.files(&self.request.config.scenarios.inputs)?;
        let declarations = self.snapshot.declarations()?;
        let mut found = BTreeMap::new();
        for InspectedTag { tag, .. } in tags {
            found
                .entry((tag.file.as_str(), tag.line))
                .or_insert_with(|| {
                    let path = self.snapshot.project.root().join(&tag.file);
                    match declarations.at(&path, tag.line) {
                        Ok(declaration) => files.of_test(&tag.file, declaration.first_line),
                        Err(reason) => Inputs {
                            list: Vec::new(),
                            doubts: vec![Doubt {
                                file: tag.file.clone(),
                                line: tag.line,
                                message: format!("its source is not certain, because {reason}"),
                            }],
                        },
                    }
                });
        }
        Ok(found)
    }

    // [impl:gate/fr-010#1]
    /// The tests, by the place of their tags, that rely on something newer than
    /// their results, such as test data that has no part in the trace.
    fn older_than_inputs<'t>(
        &self,
        tags: impl Iterator<Item = &'t InspectedTag>,
        relied_on: &BTreeMap<(&'t str, usize), Inputs>,
    ) -> Result<BTreeMap<(&'t str, usize), String>> {
        let project = &self.snapshot.project;
        let inspection = self.snapshot.inspection()?;
        let mut reports = inspection.reports.clone();
        // by report
        let mut known: Vec<BTreeMap<String, Option<String>>> = vec![BTreeMap::new(); reports.len()];
        let mut found = BTreeMap::new();
        let mut wanted = Vec::new();
        for InspectedTag { tag, results, .. } in tags {
            let place = (tag.file.as_str(), tag.line);
            let inputs = relied_on[&place].list.iter();
            let inputs: BTreeSet<&String> = inputs.flat_map(|input| &input.file).collect();
            wanted.push((place, results, inputs));
        }
        let all = wanted.iter().flat_map(|(.., inputs)| inputs);
        let all: BTreeSet<String> = all.map(|file| (*file).clone()).collect();
        inspection.read(project, &all)?;
        let mut by_results: HashMap<String, Vec<usize>> = HashMap::new();
        for (index, report) in reports.iter().enumerate() {
            if let Some(results) = &report.results {
                by_results.entry(results.clone()).or_default().push(index);
            }
        }
        for (place, results, inputs) in &wanted {
            if found.contains_key(place) {
                continue;
            }
            let about = results.iter().filter_map(|path| by_results.get(path));
            let about: BTreeSet<usize> = about.flatten().copied().collect();
            for index in about {
                let (report, known) = (&mut reports[index], &mut known[index]);
                for &file in inputs {
                    if !known.contains_key(file) {
                        let reason = report.is_older_than(project, file)?;
                        known.insert(file.clone(), reason);
                    }
                    if let Some(reason) = &known[file] {
                        found.entry(*place).or_insert_with(|| reason.clone());
                    }
                }
            }
        }
        Ok(found)
    }

    /// Whether enough of the tests ran the code that is linked to them.
    fn execution<'t>(&mut self, tags: impl Iterator<Item = &'t InspectedTag>) {
        let Some(settings) = &self.request.execution else {
            return;
        };
        let mut reports: Vec<TagReport> = Vec::new();
        let mut known = HashSet::new();
        for found in tags {
            if !known.insert(&found.tag) {
                continue;
            }
            reports.push(TagReport {
                verified: found.state == verify::TestState::Passed && found.reason.is_none(),
                tag: found.tag.clone(),
                tests: found.tests.clone(),
                reason: found.reason.clone(),
                not_applicable: found.not_applicable.clone(),
                ownership: None,
            });
        }
        let root = self.snapshot.project.root();
        match execution::measure(self.snapshot, root, &reports, settings.clone()) {
            Ok(execution) => {
                let with = |result| {
                    let pairs = execution.pairs.iter();
                    let pairs = pairs.filter(move |pair| pair.result == result);
                    pairs.map(|pair| pair.requirement.clone()).collect()
                };
                self.seen.executed = Some(with(execution::Hit::Hit));
                self.seen.missed = with(execution::Hit::Miss);
                if execution.ok {
                    return;
                }
                let finding = Finding::new(
                    "tests.not_executed",
                    Check::Tests,
                    format!(
                        "too few tests executed the code that is linked to their requirement: {}",
                        execution.share()
                    ),
                );
                self.results.add(finding, None);
            }
            Err(error) => {
                let finding = Finding::error("execution.unusable", Check::Tests, &error);
                self.results.add(finding, None);
            }
        }
    }

    fn features(&mut self) -> Result<()> {
        for feature in self.snapshot.project.features()? {
            let name = self.snapshot.project.relative(&feature.dir);
            let status = feature
                .group
                .map_err(|error| crate::error::Error::usage(error.to_string()))
                .and_then(|_| feature::status(&self.snapshot.project, Some(&name)));
            match status {
                Ok(status) => self.feature(status),
                Err(error) => {
                    let finding = Finding::error("feature.unusable", Check::Scenarios, &error);
                    self.results.add(finding.at(&name, None), None);
                }
            }
        }
        Ok(())
    }

    // [impl:gate/fr-007#2]
    fn feature(&mut self, status: FeatureReport) {
        let dir = status.feature_directory.clone();
        let prefix = format!("req:{}/", status.group);
        let selected = self.selected.iter();
        let own = selected.filter(|item| item.key.starts_with(&prefix));
        let own: Vec<String> = own.map(|item| item.id.clone()).collect();
        let exists = |name: &str| self.snapshot.project.root().join(&dir).join(name).exists();
        let (has_scenarios, has_edges) = (exists("scenarios.md"), exists("edges.md"));
        let required = &self.request.config.gate;
        for (check, there, required, name) in [
            (
                Check::Scenarios,
                has_scenarios,
                required.require_scenarios,
                "scenarios",
            ),
            (Check::Edges, has_edges, required.require_edges, "edges"),
        ] {
            if there {
                for id in &own {
                    self.results.mark(id, check, State::NotApplicable, None);
                }
            } else if required && !own.is_empty() {
                for id in &own {
                    self.results.mark(id, check, State::Fail, Some("missing"));
                }
                let finding = Finding::new(
                    format!("{name}.required"),
                    check,
                    format!("{dir}/{name}.md does not exist, and the settings demand it"),
                );
                self.results.add(finding.at(&dir, None), None);
            }
        }

        let config = &self.request.config;
        let mut settings = Settings {
            require_current_review: config.scenarios.require_current_review,
            policy: config.approvals.as_ref(),
            declared: &config.scenarios.inputs,
            only: Some(&self.ids),
            ignore_records: false,
        };
        if let Err(error) = scenarios::check_records(&self.snapshot.project, &status) {
            settings.ignore_records = true;
            let finding = Finding::error("review.malformed", Check::Review, &error);
            let file = format!("{dir}/reviews.json");
            for id in &own {
                self.results
                    .mark(id, Check::Review, State::Error, Some("unknown"));
            }
            self.results.add(finding.at(&file, None), None);
        }
        let file = format!("{dir}/scenarios.md");
        let found = match scenarios::of_feature(self.snapshot, &status, settings) {
            Ok(report) => report,
            Err(error) => {
                for id in &own {
                    for check in [Check::Scenarios, Check::Edges, Check::Review] {
                        self.results.mark(id, check, State::Error, Some("unknown"));
                    }
                }
                let finding = Finding::error("scenarios.malformed", Check::Scenarios, &error);
                self.results.add(finding.at(&file, None), None);
                return;
            }
        };
        for scenario in found.iter().flat_map(|report| &report.scenarios) {
            self.results.scenario(&file, scenario);
            let is_recorded = scenario
                .review
                .as_ref()
                .is_some_and(|review| review.recorded);
            if let Some(item) = &scenario.requirement
                && scenario.evidence != Evidence::NotApplicable
                && !is_recorded
            {
                let unreviewed = self.seen.unreviewed.entry(item.id.clone()).or_default();
                unreviewed.push(scenario.name.clone());
            }
            if let Some(review) = scenario
                .review
                .as_ref()
                .filter(|_| !settings.ignore_records)
            {
                let required = settings.require_current_review;
                self.results.review(&file, scenario, review, required);
            }
        }
        let reviews = found.as_ref().and_then(|report| report.reviews.as_ref());
        if let Some(reviews) = reviews {
            for name in &reviews.without_scenario {
                let finding = Finding::new(
                    "review.obsolete",
                    Check::Review,
                    format!("\"{name}\" was reviewed, and there is no such scenario any more"),
                );
                self.results.add(finding.at(&reviews.file, None), None);
            }
        }
        if !has_edges {
            return;
        }
        let file = format!("{dir}/edges.md");
        let scenarios = found.map_or_else(Vec::new, |report| report.scenarios);
        match edges::of_feature(self.snapshot, status, None, scenarios) {
            Ok(report) => {
                for case in &report.cases {
                    let requirement = case.requirement.as_ref();
                    if requirement.is_none_or(|item| self.ids.contains(&item.id)) {
                        self.results.edge(&file, case);
                    }
                }
            }
            Err(error) => {
                for id in &own {
                    self.results
                        .mark(id, Check::Edges, State::Error, Some("unknown"));
                }
                let finding = Finding::error("edges.malformed", Check::Edges, &error);
                self.results.add(finding.at(&file, None), None);
            }
        }
    }
}
