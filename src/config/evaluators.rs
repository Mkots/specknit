//! What the settings mean for `verify` and `scenarios`, for each command that
//! uses them.

use super::Config;
use crate::approval::Trusted;
use crate::error::{Error, Result};
use crate::project::Project;
use crate::runners::Registry;
use crate::scenarios;
use crate::verify::{self, execution};

/// For the approvals that a trusted revision demands.
pub fn trusted(revision: &str) -> Trusted<'_> {
    Trusted {
        revision,
        read: super::approvals,
    }
}

/// What `specknit.toml` says about the evidence of what the tests executed.
pub fn configured_evidence(project: &Project, config: &Config) -> Option<execution::Settings> {
    let evidence = config.verify.evidence.as_ref()?;
    Some(execution::Settings {
        path: project.root().join(evidence.path.as_ref()?),
        minimum: evidence.min_hit_percent,
    })
}

/// The reports in `specknit.toml`, or else those that are where the runners
/// write by default.
pub fn configured_inputs(
    project: &Project,
    config: &Config,
    runners: &Registry,
) -> Result<Vec<verify::Input>> {
    let root = project.root();
    let configured = &config.verify.reports;
    let require_fingerprint = config.verify.require_fingerprint;
    let retries = config.verify.retries.unwrap_or_default();
    if configured.is_empty() {
        let mut inputs = discovered(project, runners)?;
        for input in &mut inputs {
            input.require_fingerprint = require_fingerprint;
            input.retries = retries;
        }
        return Ok(inputs);
    }
    let inputs = configured.iter().map(|report| verify::Input {
        runner: Some(report.runner.clone()),
        results: report.results.as_ref().map(|path| root.join(path)),
        root: match &report.root {
            Some(path) => root.join(path),
            None => root.to_path_buf(),
        },
        source: report.source.clone(),
        projects: report.projects.clone(),
        shards: report.shards,
        coverage: report.coverage,
        matrix: config.verify.matrix.clone(),
        require_fingerprint,
        retries,
    });
    Ok(inputs.collect())
}

// [impl:reporters/fr-012#1]
/// Empty if there is neither a report nor a Cargo project.
fn discovered(project: &Project, runners: &Registry) -> Result<Vec<verify::Input>> {
    let root = project.root();
    let reported = reported(project, runners);
    let directory = reported.expected_results(project, runners);
    let has_reports = directory
        .as_ref()
        .is_some_and(|directory| root.join(directory).is_dir());
    match (root.join("Cargo.toml").is_file(), has_reports) {
        (true, true) => Err(Error::usage(format!(
            "there are reports in {}, and the default report of nextest belongs to this Cargo \
             project; name what counts in [[verify.reports]] of specknit.toml",
            directory.unwrap_or_default()
        ))),
        (true, false) => Ok(vec![verify::Input {
            root: root.to_path_buf(),
            ..verify::Input::default()
        }]),
        (false, true) => Ok(vec![reported]),
        (false, false) => Ok(Vec::new()),
    }
}

/// The reports of the runner that has a directory for them.
fn reported(project: &Project, runners: &Registry) -> verify::Input {
    let runner = runners.iter().find(|runner| runner.directory().is_some());
    verify::Input {
        runner: runner.map(|runner| runner.name().to_string()),
        root: project.root().to_path_buf(),
        ..verify::Input::default()
    }
}

pub fn review_settings(config: &Config) -> scenarios::Settings<'_> {
    scenarios::Settings {
        require_current_review: config.scenarios.require_current_review,
        policy: config.approvals.as_ref(),
        declared: &config.scenarios.inputs,
        ..scenarios::Settings::default()
    }
}
