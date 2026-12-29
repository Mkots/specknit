//! `specknit.toml` as written: its tables, and what is refused in them.
//!
//! How the tables combine is up to [`super::resolve`].

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;
use std::ops::Range;
use std::path::{Component, Path};

use serde::Deserialize;
use toml::Spanned;

use super::policy::PolicyLayer;
use super::{EnforcedBy, Enforcement, Profile};
use crate::adoption;
use crate::approval::{Pattern, Policy};
use crate::codeowners::Format;
use crate::error::{Error, Result};
use crate::impact;
use crate::inputs::Declared;
use crate::lint::Severity;
use crate::runners::{self, Registry};
use crate::verify::execution::Percent;
use crate::verify::{Coverage, FeatureProjects, RetryPolicy};

/// The whole file. The other tables are shared by the profiles. They
/// repeat the fields of [`Layer`], because serde cannot combine `flatten`
/// with `deny_unknown_fields`.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigFile {
    pub lint: LintLayer,
    pub reports: ReportsLayer,
    pub verify: VerifyLayer,
    pub untraced: UntracedLayer,
    pub gate: GateLayer,
    pub policy: PolicyLayer,
    pub adoption: Option<Adoption>,
    pub approvals: Approvals,
    pub scenarios: Scenarios,
    pub impact: Impact,
    pub export: Export,
    pub parity: Parity,
    pub coordination: Coordination,
    pub profiles: Profiles,
}

/// Not part of a [`Layer`]: a weaker profile would be a way around it.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Approvals {
    pub enabled: bool,
    pub project: Option<String>,
    pub keys: BTreeMap<String, String>,
    pub rules: Vec<ApprovalRule>,
}

/// Not part of a [`Layer`]: the record is the same everywhere.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Adoption {
    pub mode: adoption::Mode,
}

/// Not part of a [`Layer`], like the approvals.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Scenarios {
    pub require_current_review: Option<bool>,
    pub inputs: Vec<InputRule>,
}

/// Not part of a [`Layer`]: a file means the same everywhere.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Impact {
    pub documentation: Vec<String>,
    pub runtime_inputs: Vec<String>,
    pub global_inputs: Vec<String>,
}

/// Not part of a [`Layer`]: a handoff is the same everywhere.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Export {
    pub aliases: Option<Vec<String>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Parity {
    pub baseline: Vec<String>,
    pub target: Vec<String>,
}

/// Not part of a [`Layer`]: people work together in one way.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Coordination {
    pub require_signatures: bool,
    pub max_active: Option<NonZeroUsize>,
    pub members: BTreeMap<String, Vec<String>>,
    pub verifiers: BTreeMap<String, Vec<String>>,
    pub minimum_enforcement: Enforcement,
    pub enforced_by: EnforcedBy,
    pub agents: BTreeSet<String>,
    pub reviews: Vec<ReviewRule>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewRule {
    pub paths: Vec<String>,
    pub reviewers: Option<Vec<String>>,
    #[serde(default)]
    pub require_person: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputRule {
    pub of: Vec<String>,
    pub paths: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApprovalRule {
    pub paths: Vec<String>,
    pub signers: Vec<String>,
}

impl Approvals {
    /// `None` if approvals are not enabled, however incomplete the rest is.
    pub fn policy(&self, path: &Path) -> Result<Option<Policy>> {
        if !self.enabled {
            return Ok(None);
        }
        let rules = self.rules.iter();
        let rules = rules.map(|rule| (rule.paths.clone(), rule.signers.clone()));
        Policy::new(self.project.clone(), self.keys.clone(), rules.collect())
            .map(Some)
            .map_err(|message| Error::usage(format!("{}: {message}", path.display())))
    }
}

impl Coordination {
    // [impl:claims/fr-009-settings#1]
    // [impl:integration/fr-001#1]
    pub fn settings(&self, path: &Path) -> Result<super::Coordination> {
        let refused = |message: String| {
            let path = path.display();
            Err(Error::usage(format!("{path}: {message}")))
        };
        let mut names = BTreeSet::new();
        let mut owners: BTreeMap<&str, &str> = BTreeMap::new();
        let members = self.members.iter().map(|entry| ("members", entry));
        let verifiers = self.verifiers.iter().map(|entry| ("verifiers", entry));
        for (list, (name, keys)) in members.chain(verifiers) {
            // The name is a pattern for `ssh-keygen`, and a list ends at a comma.
            let allowed = |c: char| c.is_ascii_alphanumeric() || "._@+-".contains(c);
            if name.is_empty() || !name.chars().all(allowed) {
                return refused(format!(
                    "invalid name `{name}` in coordination.{list}, expected letters, digits, `.`, `_`, `@`, `+` and `-`"
                ));
            }
            // Whoever does the work must not be who attests it.
            if !names.insert(name) {
                return refused(format!(
                    "{name} is in coordination.members and in coordination.verifiers, and only one of them is possible"
                ));
            }
            if keys.is_empty() {
                return refused(format!("coordination.{list}.{name} has no key"));
            }
            for key in keys {
                let Some(content) = ssh_key(key) else {
                    return refused(format!(
                        "coordination.{list}.{name} has `{key}`, expected a public SSH key such as `ssh-ed25519 AAAA...`"
                    ));
                };
                if let Some(other) = owners.insert(content, name) {
                    return refused(format!(
                        "coordination.{list}.{name} has a key that {other} has already"
                    ));
                }
            }
        }
        if self.require_signatures && self.members.is_empty() {
            return refused(
                "coordination.require_signatures needs [coordination.members], or nobody could claim anything"
                    .to_string(),
            );
        }
        // [impl:integration/fr-002#1]
        if self.minimum_enforcement > Enforcement::Advisory && self.verifiers.is_empty() {
            return refused(format!(
                "coordination.minimum_enforcement = \"{}\" needs [coordination.verifiers], or nobody could integrate anything",
                self.minimum_enforcement.as_str()
            ));
        }
        Ok(super::Coordination {
            require_signatures: self.require_signatures,
            max_active: self.max_active.map(NonZeroUsize::get),
            members: self.members.clone(),
            verifiers: self.verifiers.clone(),
            minimum_enforcement: self.minimum_enforcement,
            enforced_by: self.enforced_by,
            agents: self.agents.clone(),
            reviews: match self.reviews() {
                Ok(reviews) => reviews,
                Err(message) => return refused(message),
            },
        })
    }

    // [impl:change-review/fr-001#1]
    fn reviews(&self) -> std::result::Result<Vec<super::ReviewRule>, String> {
        let is_known =
            |name: &String| self.members.contains_key(name) || self.verifiers.contains_key(name);
        let unknown = |list: &str, name: &String| {
            format!(
                "coordination.{list} has {name}, who is neither in coordination.members nor in coordination.verifiers"
            )
        };
        if let Some(name) = self.agents.iter().find(|name| !is_known(name)) {
            return Err(unknown("agents", name));
        }
        let mut known = BTreeSet::new();
        let rules = self.reviews.iter().map(|rule| {
            if rule.paths.is_empty() {
                return Err("an entry of coordination.reviews needs `paths`".to_string());
            }
            // Otherwise nobody could tell whether another reviewer makes it weaker.
            if let Some(path) = rule.paths.iter().find(|path| !known.insert(*path)) {
                return Err(format!("coordination.reviews has the path `{path}` twice"));
            }
            let named = rule.reviewers.iter().flatten();
            for name in named {
                if !is_known(name) {
                    return Err(unknown("reviews", name));
                }
                if rule.require_person && self.agents.contains(name) {
                    return Err(format!(
                        "coordination.reviews has {name}, who is in coordination.agents, for paths that need a person"
                    ));
                }
            }
            let reviewers: BTreeSet<String> = match &rule.reviewers {
                Some(names) => names.iter().cloned().collect(),
                None => self.members.keys().cloned().collect(),
            };
            let may = |name: &String| !rule.require_person || !self.agents.contains(name);
            let reviewers: BTreeSet<String> = reviewers.into_iter().filter(may).collect();
            if reviewers.is_empty() {
                return Err(format!(
                    "coordination.reviews has nobody who may review `{}`",
                    rule.paths.join("`, `")
                ));
            }
            let paths = rule.paths.iter().cloned();
            let paths = paths.map(|path| Pattern::new(path, "coordination.reviews"));
            Ok(super::ReviewRule {
                paths: paths.collect::<std::result::Result<_, _>>()?,
                reviewers,
                require_person: rule.require_person,
            })
        });
        rules.collect()
    }
}

/// The part of a public key that identifies it, if this is one line with a key and
/// maybe a comment. Options in front of it are refused, they would change what it
/// is allowed for.
fn ssh_key(line: &str) -> Option<&str> {
    let mut parts = line.split(' ');
    let (kind, content) = (parts.next()?, parts.next()?);
    let is_kind = ["ssh-", "ecdsa-", "sk-ssh-", "sk-ecdsa-"].iter();
    let is_kind = is_kind.clone().any(|start| kind.starts_with(start));
    let is_name = |c: char| c.is_ascii_alphanumeric() || "-@.".contains(c);
    let is_base64 = |c: char| c.is_ascii_alphanumeric() || "+/=".contains(c);
    let fits = is_kind
        && kind.chars().all(is_name)
        && !kind.contains("-cert-")
        && content.starts_with("AAAA")
        && content.chars().all(is_base64)
        && !line.contains(char::is_control);
    fits.then_some(content)
}

impl Scenarios {
    pub fn inputs(&self, path: &Path) -> Result<Vec<Declared>> {
        let refused = |message: String| Error::usage(format!("{}: {message}", path.display()));
        let patterns = |list: &[String]| {
            if list.is_empty() {
                let message = "an entry of scenarios.inputs needs `of` and `paths`";
                return Err(refused(message.to_string()));
            }
            let list = list.iter().cloned();
            let patterns = list.map(|path| Pattern::new(path, "scenarios.inputs"));
            patterns
                .collect::<std::result::Result<_, _>>()
                .map_err(refused)
        };
        let declared = self.inputs.iter().map(|rule| {
            Ok(Declared {
                of: patterns(&rule.of)?,
                paths: patterns(&rule.paths)?,
            })
        });
        declared.collect()
    }
}

impl Impact {
    // [impl:config/fr-008#1]
    pub fn settings(&self, path: &Path) -> Result<impact::Settings> {
        let patterns = |list: &[String], setting: &str| {
            let list = list.iter().cloned();
            let patterns = list.map(|pattern| Pattern::new(pattern, setting));
            patterns
                .collect::<std::result::Result<_, _>>()
                .map_err(|message: String| Error::usage(format!("{}: {message}", path.display())))
        };
        Ok(impact::Settings {
            documentation: patterns(&self.documentation, "impact.documentation")?,
            runtime_inputs: patterns(&self.runtime_inputs, "impact.runtime_inputs")?,
            global_inputs: patterns(&self.global_inputs, "impact.global_inputs")?,
        })
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Profiles {
    pub local: Layer,
    pub ci: Layer,
}

impl Profiles {
    pub fn of(&self, profile: Profile) -> &Layer {
        match profile {
            Profile::Local => &self.local,
            Profile::Ci => &self.ci,
        }
    }
}

/// Settings as written. What is left out comes from the next layer.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Layer {
    pub lint: LintLayer,
    pub reports: ReportsLayer,
    pub verify: VerifyLayer,
    pub untraced: UntracedLayer,
    pub gate: GateLayer,
    pub policy: PolicyLayer,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GateLayer {
    pub require_scenarios: Option<bool>,
    pub require_edges: Option<bool>,
    pub require_evaluation: Option<Vec<EvaluatedPath>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UntracedLayer {
    pub strict: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LintLayer {
    pub fail_on: Option<Severity>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ReportsLayer {
    pub github_actions: GithubActionsLayer,
    pub codeowners: CodeownersLayer,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GithubActionsLayer {
    pub enabled: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CodeownersLayer {
    pub enabled: Option<bool>,
    pub format: Option<Format>,
    pub path: Option<RepositoryPath>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct VerifyLayer {
    pub reports: Option<Vec<TestReportLayer>>,
    pub matrix: Option<Vec<MatrixLayer>>,
    pub evidence: EvidenceLayer,
    pub require_fingerprint: Option<bool>,
    pub retries: RetriesLayer,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MatrixLayer {
    pub features: Vec<String>,
    pub projects: Vec<String>,
    pub reason: Option<String>,
}

impl From<MatrixLayer> for FeatureProjects {
    fn from(entry: MatrixLayer) -> Self {
        Self {
            features: entry.features,
            projects: entry.projects,
            reason: entry.reason.filter(|reason| !reason.trim().is_empty()),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RetriesLayer {
    pub policy: Option<RetryPolicy>,
    pub max_flaky_percent: Option<Percent>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EvidenceLayer {
    pub path: Option<ProjectPath>,
    pub min_hit_percent: Option<Percent>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestReportLayer {
    pub runner: Spanned<String>,
    pub results: Option<ProjectPath>,
    pub root: Option<ProjectPath>,
    pub source: Option<Spanned<String>>,
    pub projects: Option<Spanned<Vec<String>>>,
    pub shards: Option<Spanned<NonZeroUsize>>,
    pub coverage: Option<Spanned<Coverage>>,
    pub task: Option<TaskName>,
}

/// The name of a script or of a task of Turborepo. It becomes an argument of a
/// command, so it must not be able to be an option or to name something else.
#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "String")]
pub struct TaskName(pub String);

impl TryFrom<String> for TaskName {
    type Error = String;

    fn try_from(name: String) -> std::result::Result<Self, String> {
        match crate::workspace::is_plain(&name) {
            true => Ok(Self(name)),
            false => Err(format!(
                "the task `{name}` can only have letters, digits and `:`, `-`, `_`, `.`, `/`, and \
                 starts with a letter or a digit"
            )),
        }
    }
}

/// A pattern of files that something has to be evaluated for.
#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "String")]
pub struct EvaluatedPath(pub Pattern);

impl TryFrom<String> for EvaluatedPath {
    type Error = String;

    fn try_from(pattern: String) -> std::result::Result<Self, String> {
        Pattern::new(pattern, "gate.require_evaluation").map(Self)
    }
}

/// A path that stays inside the project.
#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "String")]
pub struct ProjectPath(pub String);

impl TryFrom<String> for ProjectPath {
    type Error = String;

    fn try_from(path: String) -> std::result::Result<Self, String> {
        inside("project", path).map(Self)
    }
}

/// A path that stays inside the repository.
#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "String")]
pub struct RepositoryPath(pub String);

impl TryFrom<String> for RepositoryPath {
    type Error = String;

    fn try_from(path: String) -> std::result::Result<Self, String> {
        inside("repository", path).map(Self)
    }
}

pub fn inside(place: &str, path: String) -> std::result::Result<String, String> {
    let inside = |part| matches!(part, Component::Normal(_) | Component::CurDir);
    if path.is_empty() || !Path::new(&path).components().all(inside) {
        return Err(format!(
            "invalid path `{path}`, expected a path inside the {place}, relative to its root"
        ));
    }
    Ok(path)
}

// [impl:config/fr-006#1]
pub fn parse(path: &Path, text: &str, runners: &Registry) -> Result<ConfigFile> {
    let file = read(path, text)?;
    let refused = |span: Range<usize>, message: &str| refused(path, text, Some(span), message);
    let profiles = &file.profiles;
    for layer in [&file.verify, &profiles.local.verify, &profiles.ci.verify] {
        for report in layer.reports.iter().flatten() {
            let name = report.runner.get_ref();
            let Some(runner) = runners::find(runners, name) else {
                return Err(refused(
                    report.runner.span(),
                    &runners::unknown(runners, name),
                ));
            };
            let spans = [
                report.source.as_ref().map(Spanned::span),
                report.projects.as_ref().map(Spanned::span),
                report.shards.as_ref().map(Spanned::span),
                report.coverage.as_ref().map(Spanned::span),
            ];
            if let Some(span) = spans.into_iter().flatten().next()
                && runner.directory().is_none()
            {
                let message = format!(
                    "reports of `{name}` do not name a source, so `source`, `projects`, \
                     `shards` and `coverage` cannot be checked"
                );
                return Err(refused(span, &message));
            }
            if let Some(coverage) = &report.coverage
                && *coverage.get_ref() == Coverage::AllApplicableProjects
                && report
                    .projects
                    .as_ref()
                    .is_none_or(|names| names.get_ref().is_empty())
            {
                let message = "`coverage` needs `projects`, the projects that count";
                return Err(refused(coverage.span(), message));
            }
        }
    }
    Ok(file)
}

/// The tables, without a look at the names of the runners. A trusted base can
/// name one that was removed since.
pub fn read(path: &Path, text: &str) -> Result<ConfigFile> {
    toml::from_str(text).map_err(|error| {
        refused(
            path,
            text,
            error.span(),
            &error.message().replace('\n', ", "),
        )
    })
}

fn refused(path: &Path, text: &str, span: Option<Range<usize>>, message: &str) -> Error {
    let place = span.map_or(String::new(), |span| {
        let before = &text[..span.start];
        let line = before.matches('\n').count() + 1;
        let column = before.chars().rev().take_while(|c| *c != '\n').count() + 1;
        format!(":{line}:{column}")
    });
    Error::usage(format!("{}{place}: {message}", path.display()))
}
