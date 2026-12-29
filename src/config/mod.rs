//! `specknit.toml`: settings that a project commits, with a profile for local
//! work and one for CI.
//!
//! This is the only module that knows the file. Everything else gets a
//! [`Config`], in which each setting has its effective value.

mod evaluators;
mod file;
mod policy;
mod resolve;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use clap::ValueEnum;
use serde::{Deserialize, Serialize};

use crate::adoption;
use crate::approval::{Pattern, Policy};
pub use crate::codeowners::Settings as Codeowners;
use crate::error::{Error, Result};
use crate::files;
use crate::impact;
use crate::inputs::Declared;
use crate::lint::Severity;
use crate::policy::Policy as Demands;
use crate::project::Project;
use crate::runners::Registry;
use crate::verify::execution::Percent;
use crate::verify::{Coverage, FeatureProjects, Retries, RetryPolicy};
pub use evaluators::{configured_evidence, configured_inputs, review_settings, trusted};
use file::ConfigFile;

/// The settings of one profile, after inheritance and defaults.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Config {
    /// The file that was read, if the project has one.
    pub path: Option<String>,
    pub profile: Profile,
    pub lint: Lint,
    pub reports: Reports,
    pub verify: Verify,
    /// Left out unless something is set. The same in both profiles.
    #[serde(skip_serializing_if = "Scenarios::is_default")]
    pub scenarios: Scenarios,
    /// Left out unless something is set. The same in both profiles.
    #[serde(skip_serializing_if = "impact::Settings::is_default")]
    pub impact: impact::Settings,
    pub untraced: Untraced,
    /// Left out unless something is set.
    #[serde(skip_serializing_if = "Gate::is_default")]
    pub gate: Gate,
    /// What the gate demands of each requirement.
    pub policy: Demands,
    /// Left out unless the project has the table. The same in both profiles.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adoption: Option<adoption::Mode>,
    /// Left out unless something is set. The same in both profiles.
    #[serde(skip_serializing_if = "Export::is_default")]
    pub export: Export,
    /// Left out unless something is set. The same in both profiles.
    #[serde(skip_serializing_if = "Parity::is_default")]
    pub parity: Parity,
    /// Left out unless enabled. The same in both profiles.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approvals: Option<Policy>,
    /// Left out unless something is set. The same in both profiles.
    #[serde(skip_serializing_if = "Coordination::is_default")]
    pub coordination: Coordination,
}

// [impl:config/fr-002#1]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    #[default]
    Local,
    Ci,
}

impl Profile {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Ci => "ci",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Lint {
    /// The lowest severity that makes the lint fail.
    pub fail_on: Severity,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reports {
    pub github_actions: GithubActions,
    pub codeowners: Codeowners,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GithubActions {
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Verify {
    /// Empty if nothing is configured, which means the default of the
    /// default runner.
    pub reports: Vec<TestReport>,
    /// The projects of single features.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub matrix: Vec<FeatureProjects>,
    /// Left out unless configured.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<Evidence>,
    /// Whether each run has to prove which files it tested.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub require_fingerprint: bool,
    /// Left out unless configured.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retries: Option<Retries>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Scenarios {
    /// Whether only a review of the present state counts.
    pub require_current_review: bool,
    /// What tests rely on although their source does not say so.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<Declared>,
}

impl Scenarios {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// What `specknit export` looks for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Export {
    /// Names of the studied application. An empty list says that there are
    /// none, and `None` that nobody has thought about it.
    pub aliases: Option<Vec<String>>,
}

impl Export {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The test projects of the environments that `specknit parity` compares.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Parity {
    pub baseline: Vec<String>,
    pub target: Vec<String>,
}

impl Parity {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

// [impl:claims/fr-009#1]
/// What `specknit claim` demands. Only the settings on the main branch of the
/// remote count.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Coordination {
    /// Whether a claim counts only with the signature of a member.
    pub require_signatures: bool,
    /// Claims at a time for each owner.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_active: Option<usize>,
    /// The public SSH keys of each person.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub members: BTreeMap<String, Vec<String>>,
    /// The public SSH keys of those whose verdict about a change counts as
    /// attested. Nobody is in both lists.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub verifiers: BTreeMap<String, Vec<String>>,
    /// Below this level, nothing is integrated.
    pub minimum_enforcement: Enforcement,
    /// What keeps the main branch from moving without a verdict.
    pub enforced_by: EnforcedBy,
    /// Those of the names above whose key a program uses.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub agents: BTreeSet<String>,
    /// Which changed files need a review by somebody else.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reviews: Vec<ReviewRule>,
}

/// Each file that fits needs a review by one of these.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReviewRule {
    pub paths: Vec<Pattern>,
    /// Everybody who may, without agents if it has to be a person.
    pub reviewers: BTreeSet<String>,
    pub require_person: bool,
}

impl Coordination {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// How sure it is that the main branch only gets work that was claimed and checked.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Enforcement {
    /// As sure as everybody keeps to the protocol.
    #[default]
    Advisory,
    /// A verifier attested the work, and the branch can move without that.
    Checked,
    /// The branch moves only together with an attested verdict.
    Enforced,
}

impl Enforcement {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Advisory => "advisory",
            Self::Checked => "checked",
            Self::Enforced => "enforced",
        }
    }
}

/// How the level `enforced` is reached.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum EnforcedBy {
    /// A hook of the remote, which can be seen from outside.
    #[default]
    Hook,
    /// The rights on a forge. That is a statement of its administrator.
    Forge,
}

impl EnforcedBy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hook => "hook",
            Self::Forge => "forge",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Untraced {
    /// Whether a file without a requirement makes `specknit untraced` fail.
    pub strict: bool,
}

/// What `specknit gate` demands.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Gate {
    /// Whether every feature with requirements needs a `scenarios.md`.
    pub require_scenarios: bool,
    /// The same for `edges.md`.
    pub require_edges: bool,
    /// Files whose change must not lead to an empty evaluation.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub require_evaluation: Vec<Pattern>,
}

impl Gate {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// What the tests executed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Evidence {
    /// A directory, relative to the root of the project.
    pub path: Option<String>,
    pub min_hit_percent: Option<Percent>,
}

/// Results of a test run. The paths are relative to the root of the project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TestReport {
    pub runner: String,
    pub results: Option<String>,
    pub root: Option<String>,
    /// What the reports have to contain, for reports that name their source.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shards: Option<usize>,
    #[serde(skip_serializing_if = "Coverage::is_default")]
    pub coverage: Coverage,
    /// The script or the task of Turborepo that writes it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
}

impl Verify {
    // [impl:reporters/fr-022#1]
    /// What is wrong with the matrix, if something is.
    fn matrix_problem(&self) -> Option<String> {
        let mut seen: Vec<&String> = Vec::new();
        for entry in &self.matrix {
            if entry.features.is_empty() || entry.projects.is_empty() {
                return Some("an entry needs `features` and `projects`".to_string());
            }
            for feature in &entry.features {
                if seen.contains(&feature) {
                    return Some(format!("the feature `{feature}` has two entries"));
                }
                seen.push(feature);
            }
            let known = |name: &&String| self.reports.iter().any(|r| r.projects.contains(name));
            if let Some(unknown) = entry.projects.iter().find(|name| !known(name)) {
                return Some(format!(
                    "no entry in verify.reports has the project `{unknown}`"
                ));
            }
            let all = |report: &&TestReport| report.coverage == Coverage::AllApplicableProjects;
            let mut covered = self.reports.iter().filter(all).flat_map(|r| &r.projects);
            if entry.reason.is_none()
                && let Some(project) = covered.find(|name| !entry.projects.contains(name))
            {
                return Some(format!(
                    "the entry of `{}` leaves out the project `{project}`, which needs a `reason`",
                    entry.features.join("`, `")
                ));
            }
        }
        None
    }
}

impl Config {
    /// Read the project's file and resolve it for `profile`. Without a file,
    /// every setting has its default.
    pub fn load(project: &Project, profile: Profile, runners: &Registry) -> Result<Self> {
        let path = project.config_file();
        let text = files::read_text_optional(&path)?;
        let file = match &text {
            Some(text) => file::parse(&path, text, runners)?,
            None => ConfigFile::default(),
        };
        Self::of_file(&path, &file, text.as_deref(), profile)
    }

    /// The same for the text of a file in another revision, or without one.
    /// `path` is its name in messages. It can name a runner that was removed
    /// since.
    pub fn of_text(path: &Path, text: Option<&str>, profile: Profile) -> Result<Self> {
        let file = match text {
            Some(text) => file::read(path, text)?,
            None => ConfigFile::default(),
        };
        Self::of_file(path, &file, text, profile)
    }

    fn of_file(
        path: &Path,
        file: &ConfigFile,
        text: Option<&str>,
        profile: Profile,
    ) -> Result<Self> {
        let approvals = file.approvals.policy(path)?;
        let inputs = file.scenarios.inputs(path)?;
        let impact = file.impact.settings(path)?;
        policy::check(path, file)?;
        let coordination = file.coordination.settings(path)?;
        let content = text.unwrap_or_default();
        let path = text.map(|_| path.display().to_string());
        // a mistake in the other profile counts as well
        for profile in [Profile::Local, Profile::Ci] {
            let config = Self::resolve(path.clone(), file, content, profile);
            let codeowners = &config.reports.codeowners;
            if codeowners.enabled && codeowners.format.is_none() {
                return Err(Error::usage(format!(
                    "{}: reports.codeowners is enabled for the profile {} without a format, \
                     expected `format = \"github\"` or `format = \"gitlab\"`",
                    path.unwrap_or_default(),
                    profile.as_str()
                )));
            }
        }
        for profile in [Profile::Local, Profile::Ci] {
            let config = Self::resolve(path.clone(), file, content, profile);
            let evidence = config.verify.evidence;
            if evidence.is_some_and(|evidence| evidence.path.is_none()) {
                return Err(Error::usage(format!(
                    "{}: verify.evidence has a `min_hit_percent` for the profile {} without \
                     a `path`, the directory with the evidence",
                    path.unwrap_or_default(),
                    profile.as_str()
                )));
            }
        }
        for profile in [Profile::Local, Profile::Ci] {
            let retries = Self::resolve(path.clone(), file, content, profile)
                .verify
                .retries;
            let Some(retries) = retries else {
                let (own, shared) = match profile {
                    Profile::Local => (&file.profiles.local, &file.verify),
                    Profile::Ci => (&file.profiles.ci, &file.verify),
                };
                let max = own.verify.retries.max_flaky_percent;
                if max.or(shared.retries.max_flaky_percent).is_some() {
                    return Err(Error::usage(format!(
                        "{}: verify.retries has a `max_flaky_percent` for the profile {} without \
                         `policy = \"threshold\"`",
                        path.unwrap_or_default(),
                        profile.as_str()
                    )));
                }
                continue;
            };
            if retries.policy == RetryPolicy::Threshold && retries.max_flaky_percent.is_none() {
                return Err(Error::usage(format!(
                    "{}: verify.retries has the policy \"threshold\" for the profile {} without \
                     `max_flaky_percent`",
                    path.unwrap_or_default(),
                    profile.as_str()
                )));
            }
        }
        for profile in [Profile::Local, Profile::Ci] {
            let verify = Self::resolve(path.clone(), file, content, profile).verify;
            if let Some(problem) = verify.matrix_problem() {
                return Err(Error::usage(format!(
                    "{}: verify.matrix for the profile {}: {problem}",
                    path.unwrap_or_default(),
                    profile.as_str()
                )));
            }
        }
        let mut config = Self::resolve(path, file, content, profile);
        config.approvals = approvals;
        config.scenarios.inputs = inputs;
        config.impact = impact;
        config.coordination = coordination;
        Ok(config)
    }
}

/// Only the approvals, of a `specknit.toml` that is not that of the working
/// tree. `path` is its name in messages.
pub fn approvals(path: &Path, text: &str) -> Result<Option<Policy>> {
    file::read(path, text)?.approvals.policy(path)
}
