//! `specknit lint`: finds Markdown that flashtrace skips without a word.
//!
//! flashtrace reports what is wrong with the items it sees. Text that only
//! looks like an item, a keyword or a forwarding is prose to it, so a typo
//! makes a requirement vanish while the trace stays green. The linter reports
//! exactly those cases, plus breaches of the ID convention in [`crate::ident`].
//!
//! File discovery and the notion of "this is an item" come from flashtrace
//! itself, so both tools always look at the same things.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::codeowners::{self, Codeowners, Ownership};
use crate::error::{Error, Outcome, Result};
use crate::ident::{self, Id};
use crate::output::Report;
use crate::project::Project;
use crate::publish::{self, Publish};

/// Kinds that are defined in Markdown. An ID of any other kind on a line of
/// its own may well be a reference to something defined in code.
const SPEC_KINDS: [&str; 2] = ["req", "dsn"];
/// Kinds that mark a text as an attempted ID even when the rest is broken.
const KNOWN_KINDS: [&str; 4] = ["req", "dsn", "impl", "test"];
/// Directories that hold templates and prompts, never requirements.
const TOOL_DIRS: [&str; 2] = [".specify", ".claude"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Rule {
    MalformedId,
    MisplacedId,
    MalformedKeyword,
    EmptyKeyword,
    MalformedForward,
    MissingId,
    MissingNeeds,
    SampleId,
    WrongGroup,
    GroupCollision,
    InvalidGroup,
}

impl Rule {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MalformedId => "malformed-id",
            Self::MisplacedId => "misplaced-id",
            Self::MalformedKeyword => "malformed-keyword",
            Self::EmptyKeyword => "empty-keyword",
            Self::MalformedForward => "malformed-forward",
            Self::MissingId => "missing-id",
            Self::MissingNeeds => "missing-needs",
            Self::SampleId => "sample-id",
            Self::WrongGroup => "wrong-group",
            Self::GroupCollision => "group-collision",
            Self::InvalidGroup => "invalid-group",
        }
    }
}

/// How serious a finding is. The project decides whether warnings make the
/// lint fail, see [`crate::config`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub rule: Rule,
    pub severity: Severity,
    /// Relative to the project root, with `/` separators.
    pub file: String,
    /// 1-based; `None` when the finding is about a directory.
    pub line: Option<usize>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ownership: Option<Ownership>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LintReport {
    /// No finding is serious enough to fail.
    pub ok: bool,
    pub findings: Vec<Finding>,
    /// Set when owners were looked up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub codeowners: Option<codeowners::Source>,
}

impl Report for LintReport {
    fn text(&self) -> String {
        let mut lines = Vec::new();
        let mut errors = 0;
        for finding in &self.findings {
            let line = finding
                .line
                .map_or(String::new(), |line| format!(":{line}"));
            let severity = match finding.severity {
                Severity::Error => {
                    errors += 1;
                    "error"
                }
                Severity::Warning => "warning",
            };
            lines.push(format!(
                "{}{line}: {severity}: {} [{}]",
                finding.file,
                finding.message,
                finding.rule.as_str()
            ));
        }
        let warnings = self.findings.len() - errors;
        let verdict = if self.ok { "ok" } else { "not ok" };
        lines.push(if self.findings.is_empty() {
            verdict.to_string()
        } else {
            format!("{verdict}: {errors} error(s), {warnings} warning(s)")
        });
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        if self.ok {
            Outcome::Clean
        } else {
            Outcome::Defects
        }
    }
}

impl Publish for LintReport {
    const COMMAND: &'static str = "lint";
    const TEMPLATE: &'static str = include_str!("../assets/reports/lint.html");

    fn outcome(&self) -> Outcome {
        Report::outcome(self)
    }

    fn counts(&self) -> Vec<(&'static str, usize)> {
        let errors = self.of(Severity::Error).count();
        vec![
            ("errors", errors),
            ("warnings", self.findings.len() - errors),
        ]
    }

    fn entries(&self) -> Vec<String> {
        self.of(Severity::Error)
            .chain(self.of(Severity::Warning))
            .map(|finding| {
                let severity = match finding.severity {
                    Severity::Error => "",
                    Severity::Warning => "warning: ",
                };
                format!(
                    "{} {severity}{} ({})",
                    publish::place(&finding.file, finding.line),
                    publish::prose(&finding.message),
                    publish::code(finding.rule.as_str())
                )
            })
            .collect()
    }
}

impl LintReport {
    // [impl:codeowners/fr-008#1]
    /// Add the owners of each finding.
    pub fn with_owners(mut self, project: &Project, owners: Option<&Codeowners>) -> Self {
        for finding in &mut self.findings {
            // a feature directory belongs to the owners of its spec
            let spec = finding.line.is_none().then_some("/spec.md");
            let file = format!("{}{}", finding.file, spec.unwrap_or_default());
            finding.ownership = owners.and_then(|owners| owners.of(project.root(), &file));
        }
        self.codeowners = owners.map(|owners| owners.source.clone());
        self
    }

    fn of(&self, severity: Severity) -> impl Iterator<Item = &Finding> {
        self.findings.iter().filter(move |f| f.severity == severity)
    }
}

/// Lints every Markdown file flashtrace would read in the project. It fails
/// on findings of the severity `fail_on` or worse.
pub fn lint(project: &Project, fail_on: Severity) -> Result<LintReport> {
    let root = std::path::absolute(project.root()).map_err(Error::io("resolve", project.root()))?;
    let mut documents = Vec::new();
    for path in markdown_files(&root)? {
        documents.push(Document::read(&root, &path)?);
    }
    let defined: HashSet<String> = documents
        .iter()
        .flat_map(|document| &document.items)
        .map(|item| item.key.clone())
        .collect();

    let mut findings = lint_groups(project)?;
    for document in &documents {
        document.lint(&defined, &mut findings);
    }
    findings.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    // [impl:config/fr-004#1]
    let ok = match fail_on {
        Severity::Error => findings.iter().all(|f| f.severity != Severity::Error),
        Severity::Warning => findings.is_empty(),
    };
    Ok(LintReport {
        ok,
        findings,
        codeowners: None,
    })
}

/// The files flashtrace reads as specifications, in its order.
fn markdown_files(root: &Path) -> Result<Vec<PathBuf>> {
    let files = flashtrace::files::collect_files(&[root.to_string_lossy().into_owned()])
        .map_err(|error| Error::usage(error.to_string()))?;
    Ok(files
        .into_iter()
        .filter(|file| {
            let extension = flashtrace::paths::extension_of(file);
            flashtrace::parse_spec::SPEC_EXT.contains(&extension.as_str())
        })
        .map(PathBuf::from)
        .collect())
}

fn relative(root: &Path, path: &Path) -> String {
    let path = path.strip_prefix(root).unwrap_or(path);
    path.to_string_lossy().replace('\\', "/")
}

// [impl:core/fr-011#1]
fn lint_groups(project: &Project) -> Result<Vec<Finding>> {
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

/// An item as flashtrace parsed it.
struct Item {
    /// 0-based.
    line: usize,
    key: String,
    has_needs: bool,
}

struct Document {
    path: String,
    lines: Vec<String>,
    /// Per line: inside a code fence or an HTML comment.
    hidden: Vec<bool>,
    items: Vec<Item>,
}

impl Document {
    fn read(root: &Path, path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path).map_err(Error::io("read", path))?;
        Ok(Self::parse(
            relative(root, path),
            &String::from_utf8_lossy(&bytes),
        ))
    }

    fn parse(path: String, text: &str) -> Self {
        // flashtrace drops a byte order mark as well
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let items =
            flashtrace::parse_markdown::parse_markdown(&path, text, &mut vec![], &mut vec![]);
        let lines: Vec<String> = text.lines().map(str::to_string).collect();
        Self {
            path,
            hidden: hidden_lines(&lines),
            lines,
            items: items
                .into_iter()
                .map(|item| Item {
                    line: item.location.line - 1,
                    key: item.key,
                    has_needs: !item.needs.is_empty(),
                })
                .collect(),
        }
    }

    /// The feature directory name when this file is inside `specs/<feature>/`.
    fn feature_dir(&self) -> Option<&str> {
        let (dir, _) = self.path.strip_prefix("specs/")?.split_once('/')?;
        Some(dir)
    }

    fn is_feature_spec(&self) -> bool {
        self.feature_dir().is_some() && self.path.ends_with("/spec.md")
    }

    fn is_tool_file(&self) -> bool {
        self.path
            .split('/')
            .next()
            .is_some_and(|dir| TOOL_DIRS.contains(&dir))
    }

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

    fn lint(&self, defined: &HashSet<String>, findings: &mut Vec<Finding>) {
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
        let group = self
            .feature_dir()
            .and_then(|dir| ident::group_for_dir(dir).ok());
        for item in &self.items {
            let key = &item.key;
            // [impl:core/fr-009#1]
            if self.hidden[item.line] || self.is_tool_file() {
                findings.push(self.finding(
                    Rule::SampleId,
                    item.line,
                    format!("flashtrace counts the sample {key} as a real item; use a placeholder such as req:<group>/fr-001#1"),
                ));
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

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the pattern is a valid constant")
}

static HEADING: LazyLock<Regex> = LazyLock::new(|| regex(r"^#{1,6}\s"));
static BULLET: LazyLock<Regex> = LazyLock::new(|| regex(r"^\s*[-*+]\s+\S"));
// [impl:core/fr-005#1]
/// A keyword line in any spelling: indented, a bullet, bold, wrong case.
static KEYWORD: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"^\s*(?:[-*+]\s+)?[*_`]{0,3}(?i:(?P<name>needs|covers|tags))[*_`]{0,3}\s*:[*_`]{0,3}(?P<entries>.*)$",
    )
});
/// `- **FR-001**: ...`, `#### FR-001: ...` and `**FR-001**: ...`.
static REQUIREMENT: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"^\s*(?:(?:[-*+]|#{1,6})\s+[*_]{0,3}|[*_]{1,3})(?P<label>(?:FR|SC)-\d+)\b")
});
static REFERENCE: LazyLock<Regex> =
    LazyLock::new(|| regex(r"^`?[A-Za-z]+(?::[A-Za-z0-9_./-]+)?(?:#[0-9x*.]+)?`?$"));
/// What may surround an ID that was meant as a definition: list and heading
/// markers, a task checkbox.
static LINE_MARKER: LazyLock<Regex> =
    LazyLock::new(|| regex(r"^\s*(?:(?:[-*+]|#{1,6}|>|\d+[.)])\s+)*(?:\[[ xX]\]\s+)?"));
static FORWARD: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"^[\s`]*\[?\s*(?P<from>[^\s\[\]`]+)\s*-+>\s*(?P<to>[^\s\[\]`]+)\s*\]?[\s`]*$")
});
static VALID_FORWARD: LazyLock<Regex> = LazyLock::new(|| {
    let forward = flashtrace::ids::forward_src();
    regex(&format!(r"^\s*(?:{forward}|`{forward}`)\s*$"))
});
static NUMERIC_START: LazyLock<Regex> = LazyLock::new(|| regex(r"^[0-9]"));

fn canonical_keyword(name: &str) -> &'static str {
    match name.to_ascii_lowercase().as_str() {
        "needs" => "Needs",
        "covers" => "Covers",
        _ => "Tags",
    }
}

/// Whether the text after an oddly spelled keyword reads as its entries, so
/// that prose such as "tags: see the glossary below" is left alone.
fn is_reference_list(entries: &str) -> bool {
    entries.is_empty()
        || entries
            .split(',')
            .all(|entry| REFERENCE.is_match(entry.trim()))
}

/// Whether a text was meant to be an ID, valid or not.
fn looks_like_id(text: &str) -> bool {
    if text.contains("//") || text.contains(['<', '>', '{', '}']) {
        return false; // a URL or a placeholder
    }
    let Some((kind, rest)) = text.split_once(':') else {
        return false;
    };
    let known = KNOWN_KINDS.contains(&kind.to_ascii_lowercase().as_str());
    if rest.is_empty() || rest.starts_with(char::is_whitespace) {
        return false; // "test: some words"
    }
    if known {
        return !rest.contains(char::is_whitespace) || rest.contains('#');
    }
    !text.contains(char::is_whitespace)
        && rest
            .split_once('#')
            .is_some_and(|(_, revision)| NUMERIC_START.is_match(revision))
}

// [impl:core/fr-004#1]
/// The ID, valid or not, that makes up a whole line apart from Markdown markup.
fn id_on_its_own(line: &str) -> Option<&str> {
    let start = LINE_MARKER.find(line).map_or(0, |marker| marker.end());
    let text = line[start..]
        .trim()
        .trim_matches(|c| matches!(c, '*' | '`' | '[' | ']'))
        .trim();
    looks_like_id(text).then_some(text)
}

// [impl:core/fr-006#1]
/// Explains a line that was meant as a forwarding but is not one.
fn malformed_forward(line: &str) -> Option<String> {
    if VALID_FORWARD.is_match(line) {
        return None;
    }
    let m = FORWARD.captures(line)?;
    let (from, to) = (&m["from"], &m["to"]);
    if !looks_like_id(from) || !looks_like_id(to) {
        return None;
    }
    for text in [from, to] {
        if let Err(error) = Id::parse(text) {
            return Some(format!(
                "flashtrace ignores this forwarding, \"{text}\" is not an ID: {error}"
            ));
        }
    }
    Some(format!(
        "flashtrace ignores this forwarding; write [{from} --> {to}]"
    ))
}

/// Marks the lines inside code fences (delimiters included) and HTML comments.
fn hidden_lines(lines: &[String]) -> Vec<bool> {
    let mut fence: Option<(char, usize)> = None;
    let mut in_comment = false;
    lines
        .iter()
        .map(|line| {
            if let Some((marker, length)) = fence {
                if let Some((other, count, info)) = fence_run(line)
                    && other == marker
                    && count >= length
                    && info.trim().is_empty()
                {
                    fence = None;
                }
                return true;
            }
            if !in_comment && let Some((marker, count, info)) = fence_run(line) {
                // ```code``` on one line is an inline span, not a fence
                if marker == '~' || !info.contains('`') {
                    fence = Some((marker, count));
                    return true;
                }
            }
            let was_in_comment = in_comment;
            in_comment = ends_in_comment(line, in_comment);
            was_in_comment
        })
        .collect()
}

/// The marker, its length and the rest of a line that starts with a fence.
/// Any indentation counts, since a fence may sit inside a list item.
fn fence_run(line: &str) -> Option<(char, usize, &str)> {
    let text = line.trim_start();
    let marker = text.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let count = text.chars().take_while(|&c| c == marker).count();
    (count >= 3).then(|| (marker, count, &text[count..]))
}

/// Whether an HTML comment is still open after `line`. A comment opener in
/// inline code is text.
fn ends_in_comment(line: &str, mut in_comment: bool) -> bool {
    let mut at = 0;
    loop {
        let delimiter = if in_comment { "-->" } else { "<!--" };
        let Some(found) = line[at..].find(delimiter) else {
            return in_comment;
        };
        let start = at + found;
        let in_code = !in_comment && !line[..start].matches('`').count().is_multiple_of(2);
        if !in_code {
            in_comment = !in_comment;
        }
        at = start + delimiter.len();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_ids_from_ordinary_text() {
        for text in [
            "`req:001-login/fr-001#1`",
            "- **req:login/fr-001#1**",
            "#### `req:login/fr-001`",
            "`story:login/a#1`",
            "req:lo gin/fr-001#1",
        ] {
            assert!(id_on_its_own(text).is_some(), "{text}");
        }
        for text in [
            "`https://example.com/a#1`",
            "`req:<group>/fr-001#1`",
            "test: all of the above",
            "`std::fmt`",
            "`file:notes.md#section`",
            "See `req:login/fr-001#1` for details",
            "- [ ] T001 Build it (`req:login/fr-001#1`)",
            "",
        ] {
            assert!(id_on_its_own(text).is_none(), "{text}");
        }
    }

    #[test]
    fn hides_fences_and_comments() {
        let hidden = |text: &str| {
            let lines: Vec<String> = text.lines().map(str::to_string).collect();
            hidden_lines(&lines)
        };
        assert_eq!(
            hidden("a\n```md\nb\n```\nc"),
            [false, true, true, true, false]
        );
        assert_eq!(hidden("````\n```\n````\nc"), [true, true, true, false]);
        assert_eq!(hidden("a <!-- b\nc\n--> d\ne"), [false, true, true, false]);
        assert_eq!(hidden("use `<!--` here\nb"), [false, false]);
        assert_eq!(hidden("<!-- a --> b\nc"), [false, false]);
        assert_eq!(hidden("use `<!--` <!-- b\nc"), [false, true]);
    }
}
