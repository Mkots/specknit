//! Rules about the project as a whole: the ID groups of its features.

use std::collections::BTreeMap;

use super::{Finding, Rule, Severity, relative};
use crate::error::{Error, Result};
use crate::ident;
use crate::project::Project;

// [impl:core/fr-011#1]
pub fn lint(project: &Project) -> Result<Vec<Finding>> {
    let specs = project.specs_dir();
    let mut owners: BTreeMap<String, String> = BTreeMap::new();
    let mut findings = Vec::new();
    for feature in ident::feature_groups(&specs).map_err(Error::io("read", &specs))? {
        let file = relative(project.root(), &feature.dir);
        let (rule, message) = match feature.group {
            Err(error) => (Rule::InvalidGroup, error.to_string()),
            Ok(group) => match owners.get(&group) {
                Some(owner) => (
                    Rule::GroupCollision,
                    format!("the ID group \"{group}\" already belongs to {owner}; rename one"),
                ),
                None => {
                    owners.insert(group, file);
                    continue;
                }
            },
        };
        findings.push(Finding {
            rule,
            severity: Severity::Error,
            file,
            line: None,
            message,
            ownership: None,
        });
    }
    Ok(findings)
}
