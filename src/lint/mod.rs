//! `specknit lint`: finds Markdown that flashtrace skips without a word.
//!
//! flashtrace reports what is wrong with the items it sees. Text that only
//! looks like an item, a keyword or a forwarding is prose to it, so a typo
//! makes a requirement vanish while the trace stays green. The linter reports
//! exactly those cases, plus breaches of the ID convention in [`crate::ident`].
//!
//! File discovery and the notion of "this is an item" come from flashtrace
//! itself, so both tools always look at the same things.
//!
//! `document` finds and parses the files, `rules` checks each of them,
//! `groups` checks the project as a whole, `bindings` checks what they bind,
//! `changes` checks what became of requirements, `memory` checks `stack.md` and
//! the decisions, and `report` holds the result.

mod bindings;
mod changes;
mod document;
mod groups;
mod memory;
mod report;
mod rules;
mod syntax;

use std::collections::HashSet;
use std::path::Path;

use crate::error::{Error, Result};
use crate::project::Project;

pub(crate) use syntax::hidden_lines;

pub use report::{Finding, LintReport, Rule, Severity};

/// Lints every Markdown file flashtrace would read in the project. It fails
/// on findings of the severity `fail_on` or worse.
pub fn lint(project: &Project, fail_on: Severity) -> Result<LintReport> {
    let root = std::path::absolute(project.root()).map_err(Error::io("resolve", project.root()))?;
    let documents = document::read_all(&root)?;
    let defined: HashSet<String> = documents
        .iter()
        .flat_map(|document| &document.items)
        .map(|item| item.key.clone())
        .collect();

    let mut findings = groups::lint(project)?;
    for document in &documents {
        document.lint(&defined, &mut findings);
    }
    findings.extend(bindings::lint(project, &defined)?);
    findings.extend(changes::lint(project, &documents)?);
    findings.extend(memory::lint(project, &documents, &defined)?);
    findings.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    Ok(LintReport::new(findings, fail_on))
}

fn relative(root: &Path, path: &Path) -> String {
    let path = path.strip_prefix(root).unwrap_or(path);
    path.to_string_lossy().replace('\\', "/")
}
