//! `specknit.toml`: settings that a project commits, with a profile for local
//! work and one for CI.
//!
//! This is the only module that knows the file. Everything else gets a
//! [`Config`], in which each setting has its effective value.

use std::io::ErrorKind;
use std::ops::Range;
use std::path::{Component, Path};

use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use toml::Spanned;

use crate::codeowners::Format;
use crate::error::{Error, Result};
use crate::lint::Severity;
use crate::project::Project;
use crate::runners::{self, Registry};

/// The settings of one profile, after inheritance and defaults.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Config {
    /// The file that was read, if the project has one.
    pub path: Option<String>,
    pub profile: Profile,
    pub lint: Lint,
    pub reports: Reports,
    pub verify: Verify,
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

/// Whether and how reports show owners, see [`crate::codeowners`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Codeowners {
    pub enabled: bool,
    /// Always set when `enabled` is.
    pub format: Option<Format>,
    /// Relative to the root of the repository. Without it, the platform's
    /// locations are searched.
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Verify {
    /// Empty if nothing is configured, which means the default of the
    /// default runner.
    pub reports: Vec<TestReport>,
}

/// Results of a test run. The paths are relative to the root of the project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TestReport {
    pub runner: String,
    pub results: Option<String>,
    pub root: Option<String>,
}

/// The whole file. The other tables are shared by the profiles. They
/// repeat the fields of [`Layer`], because serde cannot combine `flatten`
/// with `deny_unknown_fields`.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ConfigFile {
    lint: LintLayer,
    reports: ReportsLayer,
    verify: VerifyLayer,
    profiles: Profiles,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Profiles {
    local: Layer,
    ci: Layer,
}

/// Settings as written. What is left out comes from the next layer.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Layer {
    lint: LintLayer,
    reports: ReportsLayer,
    verify: VerifyLayer,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct LintLayer {
    fail_on: Option<Severity>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ReportsLayer {
    github_actions: GithubActionsLayer,
    codeowners: CodeownersLayer,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct GithubActionsLayer {
    enabled: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct CodeownersLayer {
    enabled: Option<bool>,
    format: Option<Format>,
    path: Option<RepositoryPath>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct VerifyLayer {
    reports: Option<Vec<TestReportLayer>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TestReportLayer {
    runner: Spanned<String>,
    results: Option<ProjectPath>,
    root: Option<ProjectPath>,
}

/// A path that stays inside the project.
#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "String")]
struct ProjectPath(String);

impl TryFrom<String> for ProjectPath {
    type Error = String;

    fn try_from(path: String) -> std::result::Result<Self, String> {
        inside("project", path).map(Self)
    }
}

/// A path that stays inside the repository.
#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "String")]
struct RepositoryPath(String);

impl TryFrom<String> for RepositoryPath {
    type Error = String;

    fn try_from(path: String) -> std::result::Result<Self, String> {
        inside("repository", path).map(Self)
    }
}

fn inside(place: &str, path: String) -> std::result::Result<String, String> {
    let inside = |part| matches!(part, Component::Normal(_) | Component::CurDir);
    if path.is_empty() || !Path::new(&path).components().all(inside) {
        return Err(format!(
            "invalid path `{path}`, expected a path inside the {place}, relative to its root"
        ));
    }
    Ok(path)
}

impl Config {
    /// Read the project's file and resolve it for `profile`. Without a file,
    /// every setting has its default.
    pub fn load(project: &Project, profile: Profile, runners: &Registry) -> Result<Self> {
        let path = project.config_file();
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => Some(text),
            Err(error) if error.kind() == ErrorKind::NotFound => None,
            Err(error) => return Err(Error::io("read", &path)(error)),
        };
        let file = match &text {
            Some(text) => parse(&path, text, runners)?,
            None => ConfigFile::default(),
        };
        let path = text.map(|_| path.display().to_string());
        // a mistake in the other profile counts as well
        for profile in [Profile::Local, Profile::Ci] {
            let config = Self::resolve(path.clone(), &file, profile);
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
        Ok(Self::resolve(path, &file, profile))
    }

    // [impl:config/fr-003#1]
    fn resolve(path: Option<String>, file: &ConfigFile, profile: Profile) -> Self {
        let selected = match profile {
            Profile::Local => &file.profiles.local,
            Profile::Ci => &file.profiles.ci,
        };
        let fail_on = selected.lint.fail_on.or(file.lint.fail_on);
        let github_actions = selected.reports.github_actions.enabled;
        let github_actions = github_actions.or(file.reports.github_actions.enabled);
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
        });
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
            },
        }
    }
}

// [impl:config/fr-006#1]
fn parse(path: &Path, text: &str, runners: &Registry) -> Result<ConfigFile> {
    let refused = |span: Option<Range<usize>>, message: &str| {
        let place = span.map_or(String::new(), |span| {
            let before = &text[..span.start];
            let line = before.matches('\n').count() + 1;
            let column = before.chars().rev().take_while(|c| *c != '\n').count() + 1;
            format!(":{line}:{column}")
        });
        Error::usage(format!("{}{place}: {message}", path.display()))
    };
    let file: ConfigFile = toml::from_str(text)
        .map_err(|error| refused(error.span(), &error.message().replace('\n', ", ")))?;
    let profiles = &file.profiles;
    for layer in [&file.verify, &profiles.local.verify, &profiles.ci.verify] {
        for report in layer.reports.iter().flatten() {
            let name = report.runner.get_ref();
            if runners::find(runners, name).is_none() {
                let message = runners::unknown(runners, name);
                return Err(refused(Some(report.runner.span()), &message));
            }
        }
    }
    Ok(file)
}
