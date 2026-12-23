//! Reports outside the terminal: the run summary and step outputs of GitHub
//! Actions, and standalone HTML files.
//!
//! The commands describe what is worth showing by implementing [`Publish`].
//! This module knows the destinations and keeps repository content from
//! breaking their layout.

use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use minijinja::value::Serde;
use minijinja::{Environment, UndefinedBehavior, context};
use serde::Serialize;

use crate::error::{Error, Outcome, Result};

/// Entries in one section of the run summary. GitHub drops a step's summary
/// when it is larger than 1 MiB.
const MAX_ENTRIES: usize = 20;
/// Parts of one entry, such as the tests behind a tag.
const MAX_PARTS: usize = 3;
/// Characters of one value in the run summary.
const MAX_CHARS: usize = 300;

const BASE_TEMPLATE: &str = include_str!("../assets/reports/base.html");
const OWNERS_TEMPLATE: &str = include_str!("../assets/reports/owners.html");
/// How every HTML report starts, see [`is_html_report`].
const HTML_START: &str = "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
    <meta name=\"generator\" content=\"specknit\">\n";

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

    fn counts(&self) -> Vec<(&'static str, usize)>;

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
/// Publish what a command returned and pass on its outcome. If a destination
/// cannot be written, a clean result turns into an error. Defects and errors
/// of the command itself stay what they are.
pub fn publish<R: Publish>(destinations: &Destinations, result: Result<R>) -> Result<Outcome> {
    let mut failures = Vec::new();
    if let Some(path) = &destinations.html {
        let written = html(&result)
            .and_then(|text| std::fs::write(path, text).map_err(Error::io("write", path)));
        failures.extend(written.err());
    }
    if let Some(path) = &destinations.summary {
        failures.extend(append(path, &summary(&result, &failures)).err());
    }
    if let Some(path) = &destinations.outputs {
        let state = match State::of(&result) {
            State::Clean if !failures.is_empty() => State::Error,
            state => state,
        };
        failures.extend(append(path, &outputs(state)).err());
    }

    let outcome = result.map(|report| report.outcome());
    let returned = match outcome {
        Ok(Outcome::Clean) => failures.pop(),
        _ => None,
    };
    for failure in failures {
        eprintln!("error: {failure}");
    }
    returned.map_or(outcome, Err)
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
            Err(_) => Self::Error,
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

// [impl:reports/fr-004#1]
fn outputs(state: State) -> String {
    format!("ok={}\noutcome={}\n", state == State::Clean, state.name())
}

/// Append whole lines, also when the last line of the file is not finished.
fn append(path: &Path, text: &str) -> Result<()> {
    let write = || {
        let mut file = OpenOptions::new()
            .read(true)
            .append(true)
            .create(true)
            .open(path)?;
        let mut last = *b"\n";
        if file.metadata()?.len() > 0 {
            file.seek(SeekFrom::End(-1))?;
            file.read_exact(&mut last)?;
        }
        let separator = if last == *b"\n" { "" } else { "\n" };
        file.write_all(format!("{separator}{text}").as_bytes())
    };
    write().map_err(Error::io("write", path))
}

/// `specknit trace`, or `specknit trace --feature login`.
fn title<R: Publish>(result: &Result<R>) -> (String, Option<&str>) {
    let feature = result.as_ref().ok().and_then(Publish::feature);
    (format!("specknit {}", R::COMMAND), feature)
}

// [impl:reports/fr-001#1]
fn summary<R: Publish>(result: &Result<R>, failures: &[Error]) -> String {
    let state = State::of(result);
    let mark = match state {
        State::Clean => "✅",
        State::Defects => "❌",
        State::Error => "⚠️",
    };
    let (title, feature) = title(result);
    let feature = feature.map_or(String::new(), |name| format!(", feature {}", code(name)));
    // the empty line ends whatever block an earlier writer left open
    let mut text = format!("\n## {mark} {title}{feature}: {}\n\n", state.label());
    match result {
        // [impl:reports/fr-005#1]
        Err(error) => {
            text += &format!(
                "{}\n\nThere is no report. See the log of this step.\n",
                prose(&error.to_string())
            );
        }
        Ok(report) => {
            let (names, numbers): (Vec<_>, Vec<_>) = report
                .counts()
                .into_iter()
                .map(|(name, count)| (name, count.to_string()))
                .unzip();
            text += &format!("| {} |\n", names.join(" | "));
            text += &format!("|{}\n", " ---: |".repeat(names.len()));
            text += &format!("| {} |\n", numbers.join(" | "));
            text += &entry_list(&report.entries());
        }
    }
    for failure in failures {
        text += &format!("\n⚠️ {}\n", prose(&failure.to_string()));
    }
    text
}

// [impl:reports/fr-002#1]
fn entry_list(entries: &[String]) -> String {
    if entries.is_empty() {
        return String::new();
    }
    let shown = &entries[..entries.len().min(MAX_ENTRIES)];
    let mut text = String::from("\n");
    for entry in shown {
        text += &format!("- {entry}\n");
    }
    text += "\n";
    match entries.len() - shown.len() {
        0 => {}
        1 => text += "1 more entry is not shown. ",
        omitted => text += &format!("{omitted} more entries are not shown. "),
    }
    text + "The full report is in the log of this step.\n"
}

/// The parts of one entry, already Markdown, as an enumeration of limited
/// length.
pub fn enumerate(mut parts: Vec<String>) -> String {
    let omitted = parts.len().saturating_sub(MAX_PARTS);
    parts.truncate(MAX_PARTS);
    if omitted > 0 {
        parts.push(format!("{omitted} more"));
    }
    parts.join("; ")
}

/// One line of limited length without control characters.
fn single_line(value: &str) -> String {
    let mut chars = value
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .peekable();
    let mut line: String = chars.by_ref().take(MAX_CHARS).collect();
    if chars.peek().is_some() {
        line.push('…');
    }
    line
}

// [impl:reports/fr-003#1]
/// An ID, a path or a name as a Markdown code span, in which nothing but the
/// closing fence has a meaning.
pub fn code(value: &str) -> String {
    let value = single_line(value);
    let longest = value.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest + 1);
    // Markdown removes one space on each side again
    let pad = if longest > 0 { " " } else { "" };
    format!("{fence}{pad}{value}{pad}{fence}")
}

/// A place in a file as a Markdown code span. The line survives the cut.
pub fn place(file: &str, line: Option<usize>) -> String {
    let line = line.map_or(String::new(), |line| format!(":{line}"));
    code(&match file.char_indices().nth(MAX_CHARS - 20) {
        Some((end, _)) => format!("{}…{line}", &file[..end]),
        None => format!("{file}{line}"),
    })
}

/// A sentence as Markdown that shows it literally.
pub fn prose(value: &str) -> String {
    let mut text = String::new();
    for c in single_line(value).trim().chars() {
        if "\\`*_~[]<>&|$#!".contains(c) {
            text.push('\\');
        }
        text.push(c);
    }
    text
}

// [impl:reports/fr-008#1]
fn html<R: Publish>(result: &Result<R>) -> Result<String> {
    let state = State::of(result);
    let (mut title, feature) = title(result);
    if let Some(feature) = feature {
        title += &format!(", feature {feature}");
    }
    let report = result.as_ref().ok();
    let context = context! {
        title,
        outcome => state.name(),
        label => state.label(),
        error => result.as_ref().err().map(ToString::to_string),
        counts => Serde(report.map(Publish::counts)),
        report => Serde(report),
    };
    let render = || {
        let mut env = Environment::new();
        env.set_undefined_behavior(UndefinedBehavior::Strict);
        // [impl:reports/fr-009#1]
        // values are escaped because the names end in .html
        env.add_template("base.html", BASE_TEMPLATE)?;
        env.add_template("owners.html", OWNERS_TEMPLATE)?;
        env.add_template("details.html", R::TEMPLATE)?;
        let name = match report {
            Some(_) => "details.html",
            None => "base.html",
        };
        env.get_template(name)?.render(context)
    };
    render().map_err(|error: minijinja::Error| {
        Error::usage(format!("cannot render the HTML report: {error:#}"))
    })
}

// [impl:reports/fr-010#1]
/// Whether specknit wrote this file with `--html-report`. flashtrace reads
/// HTML files, but a report is not a source.
pub fn is_html_report(path: &Path) -> bool {
    let mut start = [0; HTML_START.len()];
    path.extension()
        .is_some_and(|ext| ext == "html" || ext == "htm")
        && File::open(path)
            .and_then(|mut file| file.read_exact(&mut start))
            .is_ok()
        && start == *HTML_START.as_bytes()
}
