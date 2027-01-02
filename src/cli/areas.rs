//! What the commands are for: checking, building and moving. The help of
//! specknit shows them in these groups.

use std::fmt::Write as _;

use clap::{Command, CommandFactory};

use super::Cli;

/// A part of specknit with its own promises, see CONTRIBUTING.md.
#[derive(Debug)]
pub struct Area {
    pub name: &'static str,
    pub purpose: &'static str,
    /// In the order of the help.
    pub commands: &'static [&'static str],
}

// [impl:areas/fr-002#1]
pub const AREAS: [Area; 3] = [
    Area {
        name: "Core",
        purpose: "check requirements, code and tests",
        commands: &[
            "status",
            "explain",
            "init",
            "check",
            "lint",
            "trace",
            "verify",
            "fingerprint",
            "coverage-files",
            "gate",
            "policy",
            "review",
            "revision",
            "impact",
            "tests",
            "replay",
            "query",
            "matrix",
            "untraced",
            "adoption",
            "scenarios",
            "edges",
            "approve",
            "reporter",
        ],
    },
    Area {
        name: "Delivery",
        purpose: "specify, plan and build with an agent",
        commands: &[
            "feature", "plan", "tasks", "claim", "auto", "context", "hook", "stack", "adr",
        ],
    },
    Area {
        name: "Migration",
        purpose: "from an existing application to a new one",
        commands: &["extract", "baseline", "export", "parity"],
    },
];

/// The command line with the help in areas.
pub fn command() -> Command {
    let command = Cli::command();
    let help = help(&command);
    command.help_template(help)
}

// [impl:areas/fr-001#1]
/// clap has no groups for commands, so this takes the place of its list.
fn help(command: &Command) -> String {
    let header = command.get_styles().get_header();
    let literal = command.get_styles().get_literal();
    let names: Vec<&str> = command.get_subcommands().map(Command::get_name).collect();
    let width = names
        .iter()
        .map(|name| name.len())
        .max()
        .unwrap_or_default();
    let mut list = String::new();
    let mut add = |title: &str, names: &[&str]| {
        let _ = write!(list, "\n{title}\n");
        for command in names
            .iter()
            .filter_map(|name| command.find_subcommand(name))
        {
            let name = command.get_name();
            let about = command.get_about().map(ToString::to_string);
            let about = about.unwrap_or_default();
            let _ = writeln!(list, "  {literal}{name:width$}{literal:#}  {about}");
        }
    };
    for area in &AREAS {
        let Area { name, purpose, .. } = area;
        add(
            &format!("{header}{name}:{header:#} {purpose}"),
            area.commands,
        );
    }
    let has_area = |name: &&str| AREAS.iter().any(|area| area.commands.contains(name));
    let others: Vec<&str> = names.into_iter().filter(|name| !has_area(name)).collect();
    if !others.is_empty() {
        add(&format!("{header}Other commands:{header:#}"), &others);
    }
    format!(
        "{{about-with-newline}}\n{{usage-heading}} {{usage}}\n{list}\n\
         `specknit help COMMAND` shows the options of a command.\n\n\
         {header}Options:{header:#}\n{{options}}{{after-help}}"
    )
}
