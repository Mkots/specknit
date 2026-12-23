//! What every command returns, and how it reaches stdout.

use std::io::Write;

use serde::Serialize;

use crate::error::Outcome;

/// A command's result: serialized as it is for `--json`, `text` otherwise.
pub trait Report: Serialize {
    /// Human-readable form, without a trailing newline.
    fn text(&self) -> String;

    /// Override when the command can find defects.
    fn outcome(&self) -> Outcome {
        Outcome::Clean
    }
}

// [impl:core/fr-026#1]
/// Print a report and return its outcome.
pub fn emit<R: Report>(report: &R, json: bool) -> Outcome {
    let text = if json { to_json(report) } else { report.text() };
    print_line(&text);
    report.outcome()
}

/// The form of a report for `--json`.
pub fn to_json(report: &impl Serialize) -> String {
    serde_json::to_string_pretty(report).expect("a report serializes")
}

/// Print one line to stdout, ignoring write errors so a closed pipe
/// (`specknit trace | head`) does not panic.
pub fn print_line(text: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{text}");
    let _ = out.flush();
}
