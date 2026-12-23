//! `specknit.toml`: settings that a project commits, with a profile for local
//! work and one for CI.
//!
//! This is the only module that knows the file. Everything else gets a
//! [`Config`], in which each setting has its effective value.

use std::io::ErrorKind;
use std::path::Path;

use clap::ValueEnum;
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::lint::Severity;
use crate::project::Project;

/// The settings of one profile, after inheritance and defaults.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Config {
    /// The file that was read, if the project has one.
    pub path: Option<String>,
    pub profile: Profile,
    pub lint: Lint,
    pub reports: Reports,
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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GithubActions {
    pub enabled: bool,
}

/// The whole file. `lint` and `reports` are shared by the profiles. They
/// repeat the fields of [`Layer`], because serde cannot combine `flatten`
/// with `deny_unknown_fields`.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ConfigFile {
    lint: LintLayer,
    reports: ReportsLayer,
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
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct GithubActionsLayer {
    enabled: Option<bool>,
}

impl Config {
    /// Read the project's file and resolve it for `profile`. Without a file,
    /// every setting has its default.
    pub fn load(project: &Project, profile: Profile) -> Result<Self> {
        let path = project.config_file();
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => Some(text),
            Err(error) if error.kind() == ErrorKind::NotFound => None,
            Err(error) => return Err(Error::io("read", &path)(error)),
        };
        let file = match &text {
            Some(text) => parse(&path, text)?,
            None => ConfigFile::default(),
        };
        let path = text.map(|_| path.display().to_string());
        Ok(Self::resolve(path, file, profile))
    }

    // [impl:config/fr-003#1]
    fn resolve(path: Option<String>, file: ConfigFile, profile: Profile) -> Self {
        let selected = match profile {
            Profile::Local => file.profiles.local,
            Profile::Ci => file.profiles.ci,
        };
        let fail_on = selected.lint.fail_on.or(file.lint.fail_on);
        let github_actions = selected.reports.github_actions.enabled;
        let github_actions = github_actions.or(file.reports.github_actions.enabled);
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
            },
        }
    }
}

// [impl:config/fr-006#1]
fn parse(path: &Path, text: &str) -> Result<ConfigFile> {
    toml::from_str(text).map_err(|error| {
        let place = error.span().map_or(String::new(), |span| {
            let before = &text[..span.start];
            let line = before.matches('\n').count() + 1;
            let column = before.chars().rev().take_while(|c| *c != '\n').count() + 1;
            format!(":{line}:{column}")
        });
        let message = error.message().replace('\n', ", ");
        Error::usage(format!("{}{place}: {message}", path.display()))
    })
}
