//! From the tables of `specknit.toml` to the effective settings: the profile
//! first, then the shared tables, then the default.

use super::file::ConfigFile;
use super::policy;
use super::{
    Codeowners, Config, Coordination, Evidence, Export, Gate, GithubActions, Lint, Parity, Profile,
    Reports, Scenarios, TestReport, Untraced, Verify,
};
use crate::impact;
use crate::lint::Severity;
use crate::verify::{Retries, RetryPolicy};

impl Config {
    // [impl:config/fr-003#1]
    /// The settings that depend on the profile. The caller adds the approvals,
    /// the declared inputs and the kinds of files.
    pub(super) fn resolve(
        path: Option<String>,
        file: &ConfigFile,
        text: &str,
        profile: Profile,
    ) -> Self {
        let selected = file.profiles.of(profile);
        let fail_on = selected.lint.fail_on.or(file.lint.fail_on);
        let github_actions = selected.reports.github_actions.enabled;
        let github_actions = github_actions.or(file.reports.github_actions.enabled);
        let strict = selected.untraced.strict.or(file.untraced.strict);
        let (own, shared) = (&selected.gate, &file.gate);
        let require_scenarios = own.require_scenarios.or(shared.require_scenarios);
        let require_edges = own.require_edges.or(shared.require_edges);
        let own_paths = own.require_evaluation.as_ref();
        let require_evaluation = own_paths.or(shared.require_evaluation.as_ref());
        let require_evaluation = require_evaluation.into_iter().flatten();
        // [impl:codeowners/fr-001#1]
        let (own, shared) = (&selected.reports.codeowners, &file.reports.codeowners);
        let codeowners = Codeowners {
            enabled: own.enabled.or(shared.enabled).unwrap_or(false),
            format: own.format.or(shared.format),
            path: own
                .path
                .as_ref()
                .or(shared.path.as_ref())
                .map(|path| path.0.clone()),
        };
        // [impl:runners/fr-002#1]
        let own = selected.verify.reports.as_ref();
        let reports = own.or(file.verify.reports.as_ref()).into_iter().flatten();
        let reports = reports.map(|report| TestReport {
            runner: report.runner.get_ref().clone(),
            results: report.results.as_ref().map(|path| path.0.clone()),
            root: report.root.as_ref().map(|path| path.0.clone()),
            source: report.source.as_ref().map(|name| name.get_ref().clone()),
            projects: report
                .projects
                .as_ref()
                .map(|names| names.get_ref().clone())
                .unwrap_or_default(),
            shards: report.shards.as_ref().map(|shards| shards.get_ref().get()),
            coverage: report
                .coverage
                .as_ref()
                .map(|coverage| *coverage.get_ref())
                .unwrap_or_default(),
            task: report.task.as_ref().map(|task| task.0.clone()),
        });
        let own = selected.verify.matrix.as_ref();
        let matrix = own.or(file.verify.matrix.as_ref()).into_iter().flatten();
        let (own, shared) = (&selected.verify, &file.verify);
        let require_fingerprint = own.require_fingerprint.or(shared.require_fingerprint);
        // [impl:verify/fr-010#1]
        let (own, shared) = (&selected.verify.retries, &file.verify.retries);
        let max = own.max_flaky_percent.or(shared.max_flaky_percent);
        let retries = own.policy.or(shared.policy).map(|policy| Retries {
            policy,
            max_flaky_percent: max.filter(|_| policy == RetryPolicy::Threshold),
        });
        let (own, shared) = (&selected.verify.evidence, &file.verify.evidence);
        let evidence = Evidence {
            path: own
                .path
                .as_ref()
                .or(shared.path.as_ref())
                .map(|path| path.0.clone()),
            min_hit_percent: own.min_hit_percent.or(shared.min_hit_percent),
        };
        let is_set = evidence.path.is_some() || evidence.min_hit_percent.is_some();
        Self {
            path,
            profile,
            lint: Lint {
                fail_on: fail_on.unwrap_or(Severity::Error),
            },
            reports: Reports {
                github_actions: GithubActions {
                    enabled: github_actions.unwrap_or(false),
                },
                codeowners,
            },
            verify: Verify {
                reports: reports.collect(),
                matrix: matrix.cloned().map(Into::into).collect(),
                evidence: is_set.then_some(evidence),
                require_fingerprint: require_fingerprint.unwrap_or(false),
                retries,
            },
            scenarios: Scenarios {
                require_current_review: file.scenarios.require_current_review.unwrap_or(false),
                inputs: Vec::new(),
            },
            impact: impact::Settings::default(),
            // [impl:untraced/fr-005#1]
            untraced: Untraced {
                strict: strict.unwrap_or(false),
            },
            gate: Gate {
                require_scenarios: require_scenarios.unwrap_or(false),
                require_edges: require_edges.unwrap_or(false),
                require_evaluation: require_evaluation.map(|path| path.0.clone()).collect(),
            },
            policy: policy::resolve(file, profile, text),
            // [impl:adoption/fr-007#1]
            adoption: file.adoption.as_ref().map(|adoption| adoption.mode),
            export: Export {
                aliases: file.export.aliases.clone(),
            },
            parity: Parity {
                baseline: file.parity.baseline.clone(),
                target: file.parity.target.clone(),
            },
            approvals: None,
            coordination: Coordination::default(),
        }
    }
}
