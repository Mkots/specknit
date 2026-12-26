//! What a project that starts with specknit has recorded, held against the rest.

use std::collections::BTreeSet;

use super::findings::Results;
use super::report::{Check, Finding};
use crate::adoption::{Files, Mode, RECORD, Record};
use crate::error::{Error, Result};
use crate::policy::{Exempt, Policy, Strength};
use crate::snapshot::Snapshot;

/// The record, and which of its checks were needed.
#[derive(Default)]
pub struct Recorded {
    record: Record,
    used: BTreeSet<(String, Exempt)>,
}

impl Recorded {
    /// Whether the gap of a requirement is excused.
    pub fn excuses(&mut self, id: &str, check: Exempt) -> bool {
        let checks = self.record.requirements.get(id);
        let is_known = checks.is_some_and(|checks| checks.contains(&check));
        if is_known {
            self.used.insert((id.to_string(), check));
        }
        is_known
    }

    /// Read the record and find the files that it does not excuse. The second
    /// part are the recorded files that need no excuse.
    pub fn load(
        snapshot: &Snapshot,
        mode: Option<Mode>,
        results: &mut Results,
    ) -> (Self, Vec<String>) {
        let Some(mode) = mode else {
            return Default::default();
        };
        match Self::read(snapshot, mode, results) {
            Ok(found) => found,
            Err(error) => {
                let finding = Finding::error("adoption.unusable", Check::Trace, &error);
                results.add(finding, None);
                Default::default()
            }
        }
    }

    // [impl:adoption/fr-003#1]
    fn read(snapshot: &Snapshot, mode: Mode, results: &mut Results) -> Result<(Self, Vec<String>)> {
        let record = Record::load(&snapshot.project)?.ok_or_else(|| {
            Error::usage(format!(
                "{RECORD} does not exist; `specknit adoption record` creates it"
            ))
        })?;
        let files = Files::compare(snapshot, &record, mode)?;
        for file in files.unrecorded {
            let mut finding = Finding::new("adoption.untraced", Check::Trace, file.message());
            finding.notes = file.tags;
            results.add(finding.at(&file.file, None), None);
        }
        let used = BTreeSet::new();
        Ok((Self { record, used }, files.closed))
    }

    /// A gap that is closed has to leave the record, or it could open again
    /// without a word.
    pub fn closed(
        &self,
        mut closed: Vec<String>,
        policy: &Policy,
        known: &BTreeSet<String>,
        selected: &BTreeSet<String>,
        results: &mut Results,
    ) {
        for (id, checks) in &self.record.requirements {
            for &check in checks {
                let is_evaluated =
                    selected.contains(id) && policy.strength(check.rule()) != Strength::Off;
                let is_used = self.used.contains(&(id.clone(), check));
                if !known.contains(id) || (is_evaluated && !is_used) {
                    closed.push(format!("{id}  {}", check.as_str()));
                }
            }
        }
        if closed.is_empty() {
            return;
        }
        let message = format!(
            "{} of the recorded gaps are closed; `specknit adoption record` takes them out",
            closed.len()
        );
        let mut finding = Finding::new("adoption.closed", Check::Trace, message);
        finding.notes = closed;
        results.add(finding.at(RECORD, None), None);
    }
}
