//! Reports outside the terminal: the run summary and step outputs of GitHub
//! Actions, and standalone HTML files.
//!
//! The commands describe what is worth showing by implementing [`Publish`].
//! This module knows the destinations and keeps repository content from
//! breaking their layout.

mod github;
mod html;
pub(crate) mod markdown;

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::{Error, Outcome, Result};
use crate::output::{Printed, conclude};

pub use markdown::{code, enumerate, place, prose};

/// A report that can be shown outside the terminal. Its serialized form is
/// what the HTML template gets as `report`.
pub trait Publish: Serialize {
    /// The subcommand, as the user types it.
    const COMMAND: &'static str;
    /// Extends `base.html` and fills its block `details`.
    const TEMPLATE: &'static str;

    fn outcome(&self) -> Outcome;

    /// The only feature the report covers, if it is limited to one.
    fn feature(&self) -> Option<&str> {
        None
    }

    /// Says more than the name of the outcome, if there is more to say.
    fn label(&self) -> Option<&'static str> {
        None
    }

    /// Step outputs besides those that every command has.
    fn outputs(&self) -> Vec<(&'static str, &'static str)> {
        Vec::new()
    }

    fn counts(&self) -> Vec<(&'static str, usize)>;

    /// What the counts cannot say, one plain sentence each.
    fn details(&self) -> Vec<String> {
        Vec::new()
    }

    /// What needs attention, the most important first. One line of Markdown
    /// each, with every value passed through [`code`], [`place`] or [`prose`].
    fn entries(&self) -> Vec<String>;
}

/// Where to publish a report, besides stdout.
#[derive(Debug, Default)]
pub struct Destinations {
    pub html: Option<PathBuf>,
    pub summary: Option<PathBuf>,
    pub outputs: Option<PathBuf>,
}

impl Destinations {
    // [impl:reports/fr-007#2]
    /// `env` looks up an environment variable. A destination of GitHub
    /// Actions whose variable is not set is left out.
    pub fn new(
        cwd: &Path,
        html: Option<&Path>,
        github_actions: bool,
        env: impl Fn(&str) -> Option<OsString>,
    ) -> Self {
        let from_env = |name| {
            let path = env(name).filter(|path| github_actions && !path.is_empty())?;
            Some(cwd.join(path))
        };
        Self {
            html: html.map(|path| cwd.join(path)),
            summary: from_env("GITHUB_STEP_SUMMARY"),
            outputs: from_env("GITHUB_OUTPUT"),
        }
    }
}

// [impl:reports/fr-006#1]
/// Publish what a command returned and pass on its outcome. A destination that
/// cannot be written, stdout included, does not affect the others, see
/// [`conclude`].
#[expect(
    clippy::disallowed_methods,
    reason = "the user names the file, and it may be anywhere"
)]
pub fn publish<R: Publish>(
    destinations: &Destinations,
    result: Result<Printed<R>>,
) -> Result<Outcome> {
    let mut failures = Vec::new();
    let result = result.map(|printed| {
        failures.extend(printed.written.err());
        printed.report
    });
    if let Some(path) = &destinations.html {
        let written = html::render(&result)
            .and_then(|text| std::fs::write(path, text).map_err(Error::io("write", path)));
        failures.extend(written.err());
    }
    if let Some(path) = &destinations.summary {
        failures.extend(github::append(path, &github::summary(&result, &failures)).err());
    }
    if let Some(path) = &destinations.outputs {
        let state = match State::of(&result) {
            State::Clean if !failures.is_empty() => State::Error,
            state => state,
        };
        failures.extend(github::append(path, &github::outputs(state, &result)).err());
    }

    conclude(result.map(|report| report.outcome()), failures)
}

/// The three exit codes by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Clean,
    Defects,
    Error,
}

impl State {
    fn of<R: Publish>(result: &Result<R>) -> Self {
        match result.as_ref().map(Publish::outcome) {
            Ok(Outcome::Clean) => Self::Clean,
            Ok(Outcome::Defects) => Self::Defects,
            Ok(Outcome::Incomplete) | Err(_) => Self::Error,
        }
    }

    /// The value of the step output `outcome`, also a CSS class.
    fn name(self) -> &'static str {
        match self {
            Self::Clean => "clean",
            Self::Defects => "defects",
            Self::Error => "error",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Clean => "clean",
            Self::Defects => "defects found",
            Self::Error => "could not run",
        }
    }
}

/// The outcome in words.
fn label<R: Publish>(result: &Result<R>) -> &'static str {
    let own = result.as_ref().ok().and_then(Publish::label);
    own.unwrap_or_else(|| State::of(result).label())
}

/// `specknit trace`, or `specknit trace --feature login`.
fn title<R: Publish>(result: &Result<R>) -> (String, Option<&str>) {
    let feature = result.as_ref().ok().and_then(Publish::feature);
    (format!("specknit {}", R::COMMAND), feature)
}
