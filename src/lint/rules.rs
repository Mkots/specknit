//! Rules about one document.

use std::collections::HashSet;

use super::document::Document;
use super::syntax::{
    BULLET, HEADING, KEYWORD, REQUIREMENT, canonical_keyword, id_on_its_own, is_reference_list,
    malformed_forward,
};
use super::{Finding, Rule, Severity};
use crate::ident::{self, Id};

/// Kinds that are defined in Markdown. An ID of any other kind on a line of
/// its own may well be a reference to something defined in code.
const SPEC_KINDS: [&str; 2] = ["req", "dsn"];

impl Document {
    fn finding(&self, rule: Rule, line: usize, message: String) -> Finding {
        Finding {
            rule,
            severity: Severity::Error,
            file: self.path.clone(),
            line: Some(line + 1),
            message,
            ownership: None,
        }
    }

    pub fn lint(&self, defined: &HashSet<String>, findings: &mut Vec<Finding>) {
        self.lint_items(findings);
        if !self.is_tool_file() {
            // templates hold placeholders, which must not be valid IDs
            self.lint_lines(defined, findings);
        }
        if self.is_feature_spec() {
            self.lint_requirements(findings);
        }
        if self.feature_dir().is_some() {
            self.lint_needs(findings);
        }
    }

    /// Checks the items flashtrace does see.
    fn lint_items(&self, findings: &mut Vec<Finding>) {
        // [impl:project-memory/fr-008#1]
        for &line in self.forwards.iter().filter(|_| self.is_memory()) {
            let message = "flashtrace hands the needs of a requirement over because of this line; mention it inside a sentence";
            findings.push(self.finding(Rule::SampleId, line, message.to_string()));
        }
        let group = self
            .feature_dir()
            .and_then(|dir| ident::group_for_dir(dir).ok());
        for item in &self.items {
            let key = &item.key;
            // [impl:core/fr-009#1]
            if self.hidden[item.line] || self.is_tool_file() {
                let message = if self.is_memory() {
                    format!(
                        "flashtrace takes this line for the definition of {key}; mention it inside a sentence"
                    )
                } else {
                    format!(
                        "flashtrace counts the sample {key} as a real item; use a placeholder such as req:<group>/fr-001#1"
                    )
                };
                findings.push(self.finding(Rule::SampleId, item.line, message));
                continue;
            }
            let path = key.split_once(':').map_or("", |(_, path)| path);
            // [impl:core/fr-010#1]
            if let Some(group) = &group
                && !path.starts_with(&format!("{group}/"))
            {
                findings.push(self.finding(
                    Rule::WrongGroup,
                    item.line,
                    format!("{key} is defined in a feature whose ID group is \"{group}\""),
                ));
            }
        }
    }

    /// Checks the lines flashtrace takes for prose.
    fn lint_lines(&self, defined: &HashSet<String>, findings: &mut Vec<Finding>) {
        let item_lines: HashSet<usize> = self.items.iter().map(|item| item.line).collect();
        // whether an ID, valid or not, was seen since the last heading
        let mut in_item = false;
        // whether bullets on the following lines belong to a keyword
        let mut in_keyword = false;
        for (index, line) in self.lines.iter().enumerate() {
            if self.hidden[index] {
                continue;
            }
            if item_lines.contains(&index) {
                in_item = true;
                in_keyword = false;
                continue;
            }
            if let Some(m) = KEYWORD.captures(line).filter(|_| in_item) {
                let name = canonical_keyword(&m["name"]);
                let entries = m["entries"].trim();
                if line.starts_with(&format!("{name}:")) {
                    let bullet_follows = self
                        .lines
                        .get(index + 1)
                        .is_some_and(|next| BULLET.is_match(next));
                    if entries.is_empty() && !bullet_follows {
                        findings.push(self.finding(
                            Rule::EmptyKeyword,
                            index,
                            format!("\"{name}:\" has no entries; list them on this line or as bullets directly below"),
                        ));
                    }
                    in_keyword = true;
                    continue;
                }
                if line.trim_start().starts_with(&format!("{name}:")) || is_reference_list(entries)
                {
                    findings.push(self.finding(
                        Rule::MalformedKeyword,
                        index,
                        format!("flashtrace ignores this line; write \"{name}:\" at the start of the line, without markup"),
                    ));
                    in_keyword = true;
                    continue;
                }
            }
            let is_bullet = BULLET.is_match(line);
            in_keyword &= is_bullet;
            if in_keyword {
                continue;
            }
            if let Some(message) = malformed_forward(line) {
                findings.push(self.finding(Rule::MalformedForward, index, message));
                continue;
            }
            if let Some(text) = id_on_its_own(line) {
                match Id::parse(text) {
                    Err(error) => {
                        in_item = true;
                        findings.push(self.finding(
                            Rule::MalformedId,
                            index,
                            format!("flashtrace ignores \"{text}\": {error}"),
                        ));
                    }
                    Ok(id)
                        if SPEC_KINDS.contains(&id.kind.as_str())
                            && !defined.contains(&id.key()) =>
                    {
                        in_item = true;
                        findings.push(self.finding(
                            Rule::MisplacedId,
                            index,
                            format!("{id} is not defined anywhere; a definition is the ID in backticks, alone on its line"),
                        ));
                    }
                    Ok(_) => {}
                }
                continue;
            }
            if HEADING.is_match(line) {
                in_item = false;
            }
        }
    }

    // [impl:core/fr-007#1]
    /// Checks the `FR-` and `SC-` entries of a feature's `spec.md`.
    fn lint_requirements(&self, findings: &mut Vec<Finding>) {
        for (index, line) in self.lines.iter().enumerate() {
            if self.hidden[index] {
                continue;
            }
            let Some(m) = REQUIREMENT.captures(line) else {
                continue;
            };
            let next = (index + 1..self.lines.len()).find(|&i| !self.lines[i].trim().is_empty());
            let label = &m["label"];
            let name = label.to_ascii_lowercase();
            let item = next.and_then(|next| self.items.iter().find(|item| item.line == next));
            if item.is_some_and(|item| is_requirement_named(&item.key, &name)) {
                continue;
            }
            // a broken or misplaced ID is reported as such, not as a missing one
            let explained = item.is_none()
                && next.is_some_and(|next| {
                    findings.iter().any(|finding| {
                        finding.file == self.path
                            && matches!(finding.rule, Rule::MalformedId | Rule::MisplacedId)
                            && finding.line == Some(next + 1)
                    })
                });
            if explained {
                continue;
            }
            let found = item.map(|item| item.key.as_str()).or_else(|| {
                // a reference to an item that is defined elsewhere
                next.and_then(|next| id_on_its_own(&self.lines[next]))
            });
            let mut finding = self.finding(
                Rule::MissingId,
                index,
                match found {
                    Some(found) => format!(
                        "{label} is followed by {found} instead of an ID of its own, so flashtrace does not see it; put `req:<group>/{name}#1` alone on the next line"
                    ),
                    None => format!(
                        "{label} has no ID, so flashtrace does not see it; put `req:<group>/{name}#1` alone on the next line"
                    ),
                },
            );
            if found.is_none() && label.starts_with("SC") {
                // success criteria that cannot be tested stay prose
                finding.severity = Severity::Warning;
                finding.message =
                    format!("{label} has no ID; give it one if an automated test can check it");
            }
            findings.push(finding);
        }
    }

    // [impl:core/fr-008#1]
    /// Checks that every requirement and design item of a feature asks for work.
    /// A design item without needs would satisfy the requirement it takes over.
    fn lint_needs(&self, findings: &mut Vec<Finding>) {
        for (position, item) in self.items.iter().enumerate() {
            let is_spec_item = item
                .key
                .split_once(':')
                .is_some_and(|(kind, _)| SPEC_KINDS.contains(&kind));
            if item.has_needs || self.hidden[item.line] || !is_spec_item {
                continue;
            }
            let end = self
                .items
                .get(position + 1)
                .map_or(self.lines.len(), |next| next.line);
            // a broken keyword line in the item's body already explains it
            let explained = findings.iter().any(|finding| {
                finding.file == self.path
                    && matches!(finding.rule, Rule::MalformedKeyword | Rule::EmptyKeyword)
                    && finding
                        .line
                        .is_some_and(|line| (item.line + 1..=end).contains(&line))
            });
            if !explained {
                findings.push(self.finding(
                    Rule::MissingNeeds,
                    item.line,
                    format!(
                        "{} needs nothing, so it always passes; add \"Needs: impl, test\"",
                        item.key
                    ),
                ));
            }
        }
    }
}

/// Whether an item's key is `req:<group>/<name>`.
fn is_requirement_named(key: &str, name: &str) -> bool {
    key.strip_prefix("req:")
        .and_then(|path| path.rsplit('/').next())
        .is_some_and(|last| last.eq_ignore_ascii_case(name))
}
