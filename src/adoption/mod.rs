//! `specknit adoption`: start with specknit in a project whose code is older
//! than its requirements.
//!
//! What is not covered today is recorded in a file. The gate excuses it and
//! nothing else, and the record can only shrink, unless somebody asks for more.
//! `record` is the file and what it excuses, `report` shows the numbers.

mod record;
mod report;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::error::{Error, Result};
use crate::gate::{self, Check, Finding, GateReport, Kind};
use crate::policy::{Exempt, Strength};
use crate::project::Project;
use crate::runners::Registry;
use crate::verify::{Input, execution};

pub use record::{Files, RECORD, Record, Unrecorded};
pub use report::{AdoptionReport, Gaps, RecordReport, Share};

/// Which files need a requirement.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    /// Those that are not recorded. Recorded ones may change.
    New,
    /// Also recorded ones, as soon as somebody changes them.
    #[default]
    NewAndChanged,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::NewAndChanged => "new-and-changed",
        }
    }
}

pub struct Request<'a> {
    pub project: &'a Project,
    pub cwd: &'a Path,
    pub config: &'a Config,
    pub runners: &'a Registry,
    pub inputs: &'a [Input],
    /// Set if what the tests executed counts as well.
    pub execution: Option<execution::Settings>,
}

impl Request<'_> {
    fn gate(&self, adoption: Option<Mode>) -> Result<GateReport> {
        let config = Config {
            adoption,
            ..self.config.clone()
        };
        let report = gate::gate(&gate::Request {
            project: self.project,
            cwd: self.cwd,
            config: &config,
            runners: self.runners,
            inputs: self.inputs,
            execution: self.execution.clone(),
            trusted_base: None,
            base: None,
            revision_base: None,
        });
        let unknown = report.findings.iter().find(|finding| {
            // What is missing is not known without the documents. Missing
            // results of tests say nothing about it.
            let is_unreadable = |end| finding.code.ends_with(end);
            finding.kind == Kind::Error
                && (is_unreadable(".malformed")
                    || ["project.unusable", "feature.unusable"].contains(&finding.code.as_str()))
        });
        match unknown {
            Some(finding) => {
                let lines = std::iter::once(&finding.message).chain(&finding.notes);
                let lines: Vec<&str> = lines.map(String::as_str).collect();
                Err(Error::usage(lines.join("\n")))
            }
            None => Ok(report),
        }
    }

    fn mode(&self) -> Mode {
        self.config.adoption.unwrap_or_default()
    }
}

/// What the policy misses among these findings. Whether a test ran its code depends on the
/// machine, so that is never recorded.
fn missing(findings: &[Finding]) -> BTreeMap<String, BTreeSet<Exempt>> {
    let mut missing: BTreeMap<String, BTreeSet<Exempt>> = BTreeMap::new();
    for finding in findings {
        let check = finding.code.strip_prefix("policy.");
        let mut checks = Exempt::ALL.into_iter();
        let check = checks.find(|known| check == Some(known.as_str()));
        if let (Some(check), Some(id)) = (check, &finding.requirement)
            && check != Exempt::Execution
        {
            missing.entry(id.clone()).or_default().insert(check);
        }
    }
    missing
}

// [impl:adoption/fr-005#1]
/// The numbers of the project. The gate gives the verdict.
pub fn adoption(request: &Request) -> Result<AdoptionReport> {
    let mode = request.mode();
    let record = Record::load(request.project)?;
    let gate = request.gate(record.as_ref().map(|_| mode))?;
    let recorded = record.clone().unwrap_or_default();
    let files = Files::compare(request.project, &recorded, mode)?;
    let unrecorded = match record {
        Some(_) => Gaps {
            files: files.unrecorded.into_iter().map(|file| file.file).collect(),
            requirements: missing(&gate.findings),
        },
        None => Gaps::default(),
    };
    Ok(AdoptionReport {
        mode,
        active: request.config.adoption.is_some(),
        recorded: record.map(Gaps::from),
        files: Share::new(files.linked, files.inspected),
        traced: Share::of(&gate, Check::Trace).unwrap_or(Share::new(0, 0)),
        tested: Share::of(&gate, Check::Tests),
        unrecorded,
        closed: files.closed,
    })
}

// [impl:adoption/fr-001#1]
// [impl:adoption/fr-004#1]
/// Record what is not covered. Later, only take away what is covered since,
/// unless `accept_new` is set.
pub fn record(request: &Request, accept_new: bool) -> Result<RecordReport> {
    let mode = request.mode();
    let old = Record::load(request.project)?;
    let gate = request.gate(None)?;
    let before = old.clone().unwrap_or_default();
    let files = Files::compare(request.project, &before, mode)?;
    let mut requirements = missing(&gate.findings);
    let warned = missing(&gate.warnings);
    // The policy of another profile can demand more than this one.
    for (id, checks) in &before.requirements {
        let exists = gate.requirements.iter().any(|item| item.id == *id);
        let checks = checks.iter().copied().filter(|check| {
            exists
                && match request.config.policy.strength(check.rule()) {
                    Strength::Off => true,
                    Strength::Warning => warned.get(id).is_some_and(|w| w.contains(check)),
                    Strength::Error => false,
                }
        });
        let checks: BTreeSet<Exempt> = checks.collect();
        if !checks.is_empty() {
            requirements.entry(id.clone()).or_default().extend(checks);
        }
    }
    let mut now = Record {
        files: files.gaps,
        requirements,
        ..Record::default()
    };
    let mut added = Gaps::default();
    if old.is_some() {
        added.files = files.unrecorded.into_iter().map(|file| file.file).collect();
        for (id, checks) in &now.requirements {
            let known = before.requirements.get(id);
            let new = checks.iter().copied();
            let new = new.filter(|check| known.is_none_or(|known| !known.contains(check)));
            let new: BTreeSet<Exempt> = new.collect();
            if !new.is_empty() {
                added.requirements.insert(id.clone(), new);
            }
        }
        for (file, hash) in &mut now.files {
            // Without consent, the text that was recorded stays the one that counts.
            if let Some(known) = before.files.get(file)
                && !accept_new
            {
                hash.clone_from(known);
            }
        }
        if !accept_new {
            let is_known = |file: &String| before.files.contains_key(file);
            now.files.retain(|file, _| is_known(file));
            for (id, new) in &added.requirements {
                if let Some(checks) = now.requirements.get_mut(id) {
                    checks.retain(|check| !new.contains(check));
                }
            }
            now.requirements.retain(|_, checks| !checks.is_empty());
        }
    }
    if old.as_ref() != Some(&now) {
        now.write(request.project)?;
    }
    let closed_files = before.files.keys();
    let closed_files = closed_files.filter(|file| !now.files.contains_key(*file));
    let closed_checks = before.requirements.iter().flat_map(|(id, checks)| {
        let left = now.requirements.get(id);
        let closed = checks.iter();
        closed.filter(move |check| left.is_none_or(|left| !left.contains(check)))
    });
    Ok(RecordReport {
        ok: accept_new || added.is_empty(),
        first: old.is_none(),
        active: request.config.adoption.is_some(),
        closed: closed_files.count() + closed_checks.count(),
        recorded: Gaps::from(now),
        accepted: accept_new,
        added,
    })
}
