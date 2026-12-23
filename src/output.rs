//! What every command returns, and how it reaches stdout.

use std::fmt::Display;
use std::io::{ErrorKind, Write};
use std::path::Path;

use serde::Serialize;

use crate::error::{Error, Outcome, Result};

/// A command's result: serialized as it is for `--json`, `text` otherwise.
pub trait Report: Serialize {
    /// Human-readable form, without a trailing newline.
    fn text(&self) -> String;

    /// Override when the command can find defects.
    fn outcome(&self) -> Outcome {
        Outcome::Clean
    }
}

/// A report that was printed, or not: the other destinations still get it.
pub struct Printed<R> {
    pub report: R,
    pub written: Result<()>,
}

/// Print a report and return its outcome, see [`conclude`].
pub fn emit<R: Report>(report: &R, json: bool) -> Result<Outcome> {
    let failure = print(report, json).err();
    conclude(Ok(report.outcome()), failure.into_iter().collect())
}

// [impl:core/fr-026#1]
/// Print a report. Nothing is printed if it has no JSON form.
pub fn print<R: Report>(report: &R, json: bool) -> Result<()> {
    let text = if json {
        to_json(report)?
    } else {
        report.text()
    };
    print_line(&text)
}

// [impl:core/fr-032#1]
/// The end of a command some of whose output could not be written. A clean
/// result turns into an error. Defects and errors of the command itself stay
/// what they are, and the failures are only named on stderr.
pub fn conclude(outcome: Result<Outcome>, mut failures: Vec<Error>) -> Result<Outcome> {
    let returned = match outcome {
        Ok(Outcome::Clean) => failures.pop(),
        _ => None,
    };
    for failure in failures {
        print_message("error", &failure);
    }
    returned.map_or(outcome, Err)
}

/// Indented JSON, as for `--json`. This is an [`Error::Json`] if the
/// `Serialize` of the value fails, or if a map in it has keys that JSON
/// cannot have. The reports of specknit do neither.
pub fn to_json(value: &impl Serialize) -> Result<String> {
    serde_json::to_string_pretty(value).map_err(Error::Json)
}

/// Print one line to stdout. A closed pipe (`specknit trace | head`) is no
/// error: the reader has what it wants.
pub fn print_line(text: &str) -> Result<()> {
    let mut out = std::io::stdout().lock();
    let written = writeln!(out, "{text}").and_then(|()| out.flush());
    match written {
        Err(error) if error.kind() == ErrorKind::BrokenPipe => Ok(()),
        written => written.map_err(Error::io("write", Path::new("the standard output"))),
    }
}

/// Print a message to stderr. There is no place left to report a failure to,
/// and `eprintln!` would panic.
pub fn print_message(kind: &str, message: &dyn Display) {
    let _ = writeln!(std::io::stderr(), "{kind}: {message}");
}
