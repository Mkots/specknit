//! The run summary and the step outputs of GitHub Actions.

use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use super::{Publish, State, code, label, prose, title};
use crate::error::{Error, Result};

/// Entries in one section of the run summary. GitHub drops a step's summary
/// when it is larger than 1 MiB.
const MAX_ENTRIES: usize = 20;

// [impl:reports/fr-004#1]
pub fn outputs<R: Publish>(state: State, result: &Result<R>) -> String {
    let mut text = format!("ok={}\noutcome={}\n", state == State::Clean, state.name());
    for (name, value) in result.iter().flat_map(Publish::outputs) {
        text += &format!("{name}={value}\n");
    }
    text
}

/// Append whole lines, also when the last line of the file is not finished.
#[expect(
    clippy::disallowed_methods,
    reason = "GitHub Actions names the file, and it may be anywhere"
)]
pub fn append(path: &Path, text: &str) -> Result<()> {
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

// [impl:reports/fr-001#1]
pub fn summary<R: Publish>(result: &Result<R>, failures: &[Error]) -> String {
    let state = State::of(result);
    let mark = match state {
        State::Clean => "✅",
        State::Defects => "❌",
        State::Error => "⚠️",
    };
    let (title, feature) = title(result);
    let feature = feature.map_or(String::new(), |name| format!(", feature {}", code(name)));
    // the empty line ends whatever block an earlier writer left open
    let mut text = format!("\n## {mark} {title}{feature}: {}\n\n", label(result));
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
            let details = report.details();
            if !details.is_empty() {
                text += &format!("\n{}\n", prose(&details.join("; ")));
            }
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
