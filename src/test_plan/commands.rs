//! Commands for the developer or agent to run.

use std::collections::{BTreeMap, BTreeSet};

use super::Repository;
use super::report::{Scope, SelectedPackage, SuggestedCommand};

const TURBO: &str = "pnpm exec turbo run";

// [impl:test-plan/fr-004#2]
/// The commands for the selected packages.
pub fn suggest(repository: &Repository, packages: &[SelectedPackage]) -> Vec<SuggestedCommand> {
    let mut commands = Vec::new();
    for scope in [Scope::Direct, Scope::Affected] {
        // Those of Turborepo come first.
        let mut scripts: BTreeMap<(&str, bool), Vec<&SelectedPackage>> = BTreeMap::new();
        for package in packages.iter().filter(|package| package.scope == scope) {
            for script in &package.scripts {
                let is_direct = !repository.is_turbo_task(&package.dir, script);
                let group = scripts.entry((script, is_direct)).or_default();
                group.push(package);
            }
        }
        for ((script, is_direct), packages) in scripts {
            let filters = packages.iter().map(|package| {
                let filter = format!("--filter={}", package.name);
                quote(&filter)
            });
            let filters = filters.collect::<Vec<_>>().join(" ");
            let script = quote(script);
            let command = if is_direct {
                format!("pnpm {filters} --no-bail run {script}")
            } else {
                format!("{TURBO} {script} --continue --force {filters}")
            };
            commands.push(SuggestedCommand {
                scope,
                command,
                packages: packages.iter().map(|p| p.name.clone()).collect(),
                reports: packages.iter().flat_map(|p| p.reports.clone()).collect(),
            });
        }
    }
    commands
}

/// The commands for all tests. The scripts of the packages count, whatever they
/// are called.
pub fn full_suite(repository: &Repository) -> Vec<String> {
    let workspace = repository.workspace;
    if !workspace.turborepo && workspace.root_scripts.contains("test") {
        return vec!["pnpm run test".to_string()];
    }
    let mut turbo: BTreeSet<String> = BTreeSet::new();
    let mut direct: BTreeSet<String> = BTreeSet::new();
    for package in &workspace.packages {
        for script in repository.scripts(package) {
            let list = match repository.is_turbo_task(&package.dir, &script) {
                true => &mut turbo,
                false => &mut direct,
            };
            list.insert(script);
        }
    }
    let mut commands = Vec::new();
    if !turbo.is_empty() {
        let tasks: Vec<String> = turbo.iter().map(|task| quote(task)).collect();
        let tasks = tasks.join(" ");
        commands.push(format!("{TURBO} {tasks} --continue --force"));
    }
    let direct = direct.iter().map(|script| {
        let script = quote(script);
        format!("pnpm --recursive --no-bail run {script}")
    });
    commands.extend(direct);
    let root = repository.root_tasks();
    commands.extend(root.map(|task| format!("pnpm run {}", quote(task))));
    commands
}

/// Names come from the project, and the command is meant to be copied.
pub fn quote(text: &str) -> String {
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
