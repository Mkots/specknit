//! Rules about the bindings of the features, see [`crate::bindings`].

use std::collections::HashSet;

use super::{Finding, Rule, Severity};
use crate::bindings::{FILE, load};
use crate::error::Result;
use crate::files::list_files;
use crate::project::Project;

// [impl:bindings/fr-004#1]
/// `defined` has the items of the project without their revisions.
pub fn lint(project: &Project, defined: &HashSet<String>) -> Result<Vec<Finding>> {
    let mut findings = Vec::new();
    let mut files: Option<Vec<String>> = None;
    for feature in project.features()? {
        let Ok(group) = &feature.group else {
            continue;
        };
        let Some(bindings) = load(project, &feature.dir, group)? else {
            continue;
        };
        let file = project.relative(&feature.dir.join(FILE));
        let mut add = |rule, severity, line, message| {
            findings.push(Finding {
                rule,
                severity,
                file: file.clone(),
                line: Some(line),
                message,
                ownership: None,
            });
        };
        let bindings = match bindings {
            Ok(bindings) => bindings,
            Err((line, message)) => {
                add(Rule::BrokenBinding, Severity::Error, line, message);
                continue;
            }
        };
        let files = files.get_or_insert_with(|| list_files(project.root()));
        for binding in bindings {
            for name in binding.requirements {
                if !defined.contains(&name.key) {
                    let message = format!("there is no requirement `{}`", name.text);
                    add(Rule::BrokenBinding, Severity::Error, name.line, message);
                }
            }
            for (_, pattern, line) in binding.files {
                if !files.iter().any(|file| pattern.matches(file)) {
                    let message = format!("the pattern `{}` fits no file", pattern.as_str());
                    add(Rule::DeadPattern, Severity::Warning, line, message);
                }
            }
        }
    }
    Ok(findings)
}
