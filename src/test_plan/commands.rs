//! Commands for the developer or agent to run.

use std::collections::BTreeMap;

use super::report::{Scope, SelectedPackage, SuggestedCommand};
use crate::workspace::Workspace;

// [impl:test-plan/fr-004#1]
/// The commands for the selected packages, and the one for all of them.
pub fn suggest(
    workspace: Option<&Workspace>,
    packages: &[SelectedPackage],
    uncertain: &mut Vec<String>,
) -> (Vec<SuggestedCommand>, Option<String>) {
    let Some(workspace) = workspace else {
        return (Vec::new(), None);
    };
    let mut commands = Vec::new();
    for scope in [Scope::Direct, Scope::Affected] {
        let mut scripts: BTreeMap<&str, Vec<&SelectedPackage>> = BTreeMap::new();
        for package in packages.iter().filter(|package| package.scope == scope) {
            if package.scripts.is_empty() {
                uncertain.push(format!("{} has no script for its tests", package.name));
            }
            for script in &package.scripts {
                scripts.entry(script).or_default().push(package);
            }
        }
        for (script, packages) in scripts {
            let filters = packages.iter().map(|package| {
                let filter = format!("--filter={}", package.name);
                quote(&filter)
            });
            let filters = filters.collect::<Vec<_>>().join(" ");
            let command = if workspace.turborepo && script == "test" {
                format!("pnpm exec turbo run test --continue --force {filters}")
            } else {
                format!("pnpm {filters} --no-bail run {}", quote(script))
            };
            commands.push(SuggestedCommand {
                scope,
                command,
                packages: packages.iter().map(|p| p.name.clone()).collect(),
                reports: packages.iter().flat_map(|p| p.reports.clone()).collect(),
            });
        }
    }
    let suite = if workspace.turborepo {
        "pnpm exec turbo run test --continue --force"
    } else if workspace.root_scripts.contains("test") {
        "pnpm run test"
    } else {
        "pnpm --recursive --no-bail run test"
    };
    (commands, Some(suite.to_string()))
}

/// Names come from the project, and the command is meant to be copied.
fn quote(text: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "@/._-:=".contains(c);
    if text.chars().all(plain) {
        text.to_string()
    } else {
        format!("'{}'", text.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_cannot_add_a_command() {
        assert_eq!(quote("--filter=@a/b"), "--filter=@a/b");
        assert_eq!(quote("a; rm 'x'"), r"'a; rm '\''x'\'''");
    }
}
