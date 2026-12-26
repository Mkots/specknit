//! Links in Markdown documents, and what they lead to in the repository.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use crate::context::mentions;
use crate::documents::hidden_lines;
use crate::files::{normalize, read_optional};
use crate::project::Project;

/// Characters of a line that is shown as evidence.
const MAX_LINE: usize = 200;

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the pattern is a valid constant")
}

/// A link as it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// 1-based.
    pub line: usize,
    pub label: String,
    pub target: String,
}

/// Where a link inside of the repository leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub path: PathBuf,
    /// Without the `#`.
    pub fragment: Option<String>,
}

/// The links outside of code and comments.
pub fn links(text: &str) -> Vec<Link> {
    let lines: Vec<String> = text.lines().map(str::to_string).collect();
    let visible = hidden_lines(&lines).into_iter().map(|hidden| !hidden);
    let numbered = lines.iter().enumerate().zip(visible);
    numbered
        .filter(|(_, visible)| *visible)
        .flat_map(|((index, line), _)| in_line(&without_comments(line), index + 1))
        .collect()
}

/// A line without the comments in it. One that goes on starts at the end, and
/// quoted as code it is text.
pub fn without_comments(line: &str) -> String {
    let mut line = line.to_string();
    let mut from = 0;
    while let Some(at) = line[from..].find("<!--").map(|at| from + at) {
        if is_in_code(&line, at) {
            from = at + 4;
            continue;
        }
        let end = line[at..]
            .find("-->")
            .map_or(line.len(), |end| at + end + 3);
        line.replace_range(at..end, "");
        from = at;
    }
    line
}

fn is_in_code(line: &str, at: usize) -> bool {
    !line[..at].matches('`').count().is_multiple_of(2)
}

/// The links in one line or table cell.
pub fn in_line(text: &str, line: usize) -> Vec<Link> {
    // The target can be in angle brackets, and a title can follow it.
    static INLINE: LazyLock<Regex> = LazyLock::new(|| {
        regex(
            r#"\[((?:[^\[\]]|\[[^\[\]]*\])*)\]\(\s*(?:<([^<>]*)>|([^\s()]*(?:\([^\s()]*\)[^\s()]*)*))(?:\s+["'(][^)]*)?\)"#,
        )
    });
    static DEFINITION: LazyLock<Regex> =
        LazyLock::new(|| regex(r"^ {0,3}\[([^\]^][^\]]*)\]:\s*<?([^\s<>]+)>?"));
    let found = INLINE.captures_iter(text);
    let found = found.filter(|m| !is_in_code(text, m.get(0).map_or(0, |all| all.start())));
    let inline = found.map(|m| (m[1].to_string(), m.get(2).or(m.get(3))));
    let definition = DEFINITION.captures(text);
    let definition = definition.map(|m| (m[1].to_string(), m.get(2)));
    let all = inline.chain(definition);
    all.map(|(label, target)| Link {
        line,
        label,
        target: target.map_or(String::new(), |target| target.as_str().to_string()),
    })
    .collect()
}

impl Link {
    /// The place in the repository for a link in the document `from`, a path
    /// from the root of the project. `None` for a web address.
    pub fn resolve(&self, project: &Project, from: &str) -> Option<Target> {
        static SCHEME: LazyLock<Regex> =
            LazyLock::new(|| regex(r"^(?:[A-Za-z][A-Za-z0-9+.-]*:|//)"));
        if SCHEME.is_match(&self.target) {
            return None;
        }
        let (path, fragment) = match self.target.split_once('#') {
            Some((path, fragment)) => (path, Some(decoded(fragment))),
            None => (self.target.as_str(), None),
        };
        let path = decoded(path);
        let from = project.root().join(from);
        let path = if path.is_empty() {
            from
        } else if let Some(path) = path.strip_prefix('/') {
            // as on GitHub
            project.repository_root().join(path)
        } else {
            from.parent().unwrap_or(&from).join(path)
        };
        Some(Target {
            path: normalize(&path),
            fragment: fragment.filter(|fragment| !fragment.is_empty()),
        })
    }

    /// The label if it is nothing but a word in backticks.
    pub fn word(&self) -> Option<&str> {
        let word = self.label.trim().strip_prefix('`')?.strip_suffix('`')?;
        (!word.is_empty() && !word.contains('`')).then_some(word)
    }
}

/// `%20` and the like as the characters that they stand for.
pub fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let hex = text.get(at + 1..at + 3).filter(|_| bytes[at] == b'%');
        match hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
            Some(byte) => {
                decoded.push(byte);
                at += 3;
            }
            None => {
                decoded.push(bytes[at]);
                at += 1;
            }
        }
    }
    String::from_utf8(decoded).unwrap_or_else(|_| text.to_string())
}

impl Target {
    /// Why the link leads to nothing.
    pub fn problem(&self, project: &Project) -> Option<String> {
        let name = project.relative(&self.path);
        if !self.path.exists() {
            return Some(format!("{name} does not exist"));
        }
        let fragment = self.fragment.as_ref()?;
        let is_markdown = self.path.extension().is_some_and(|e| e == "md");
        if !is_markdown || !self.path.is_file() {
            return None;
        }
        let text = String::from_utf8_lossy(&std::fs::read(&self.path).ok()?).into_owned();
        let wanted = fragment.to_lowercase();
        let has = headings(&text).iter().any(|h| h.anchor == wanted)
            || ["id", "name"]
                .iter()
                .any(|name| text.contains(&format!("{name}=\"{fragment}\"")));
        (!has).then(|| format!("{name} has no heading #{fragment}"))
    }

    // [impl:project-memory/fr-003#1]
    /// The first line of the file that is about `word`, with its number. A
    /// line that starts with the word is preferred, because a manifest also
    /// mentions its dependencies elsewhere. Files outside of the repository
    /// are not read.
    pub fn line_with(&self, project: &Project, word: &str) -> Option<(usize, String)> {
        let real = self.path.canonicalize().ok()?;
        let root = project.repository_root().canonicalize().ok()?;
        if !real.starts_with(root) || !real.is_file() {
            return None;
        }
        let text = read_optional(&real).ok()??;
        let text = String::from_utf8_lossy(&text);
        let found = |line: &&str| mentions(line, word);
        let starts = |line: &str| {
            let line = line.trim_start_matches([' ', '\t', '"', '\'', '[', '-', '<']);
            line.starts_with(word)
        };
        let lines = || text.lines().enumerate().filter(|(_, line)| found(line));
        let (index, line) = lines()
            .find(|(_, line)| starts(line))
            .or_else(|| lines().next())?;
        let mut shown: String = line.trim().chars().take(MAX_LINE).collect();
        if line.trim().chars().count() > MAX_LINE {
            shown.push('…');
        }
        Some((index + 1, shown))
    }

    /// The word that `label` names in this file. A label that repeats the name
    /// of the file is no such word.
    pub fn word<'a>(&self, link: &'a Link) -> Option<&'a str> {
        let word = link.word()?;
        let path = self.path.to_string_lossy().replace('\\', "/");
        let is_name = path.ends_with(word.trim_start_matches(['.', '/']).trim_end_matches('/'));
        (self.path.is_file() && self.fragment.is_none() && !is_name).then_some(word)
    }
}

/// A heading of a document, with the anchor that GitHub gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    /// 1-based.
    pub line: usize,
    pub level: usize,
    pub title: String,
    pub anchor: String,
}

pub fn headings(text: &str) -> Vec<Heading> {
    static HEADING: LazyLock<Regex> =
        LazyLock::new(|| regex(r"^ {0,3}(#{1,6})\s+(.*?)(?:\s+#+)?\s*$"));
    static LABEL: LazyLock<Regex> = LazyLock::new(|| regex(r"\[([^\]]*)\]\([^)]*\)"));
    let lines: Vec<String> = text.lines().map(str::to_string).collect();
    let hidden = hidden_lines(&lines);
    let mut headings: Vec<Heading> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let Some(m) = HEADING.captures(line).filter(|_| !hidden[index]) else {
            continue;
        };
        let title = m[2].to_string();
        let words = LABEL.replace_all(&title, "$1").to_lowercase();
        let words = words.chars().filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || matches!(c, '-' | '_') => Some(c),
            _ => None,
        });
        let base: String = words.collect();
        let is_taken = |anchor: &String| headings.iter().any(|h| h.anchor == *anchor);
        let mut anchor = base.clone();
        let mut number = 0;
        while is_taken(&anchor) {
            number += 1;
            anchor = format!("{base}-{number}");
        }
        headings.push(Heading {
            line: index + 1,
            level: m[1].len(),
            title,
            anchor,
        });
    }
    headings
}

/// Whether `file` is `path` or below it. Both start at the root of the project.
pub fn covers(path: &str, file: &str) -> bool {
    !path.is_empty() && Path::new(file).starts_with(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_found_where_markdown_has_them() {
        let text = "See [a](b.md#c) and [`x` y](<d e.md> \"title\").\n\
                    ```\n[no](no.md)\n```\n<!--\n[no](no.md)\n-->\n\
                    `[no](no.md)` <!-- [no](no.md) --> but [f](g_(h).md)\n[ref]: ../i.md\n";
        let found = links(text);
        let found: Vec<_> = found
            .iter()
            .map(|link| (link.line, link.label.as_str(), link.target.as_str()))
            .collect();
        assert_eq!(
            found,
            [
                (1, "a", "b.md#c"),
                (1, "`x` y", "d e.md"),
                (8, "f", "g_(h).md"),
                (9, "ref", "../i.md"),
            ]
        );
    }

    #[test]
    fn a_link_starts_at_its_document() {
        let project = Project::at("/project");
        let resolve = |target: &str| {
            let link = &in_line(&format!("[a]({target})"), 1)[0];
            let target = link.resolve(&project, ".specify/memory/stack.md")?;
            Some((project.relative(&target.path), target.fragment))
        };
        let place = |path: &str, fragment: Option<&str>| {
            Some((path.to_string(), fragment.map(str::to_string)))
        };
        assert_eq!(resolve("../../src/a%20b.rs"), place("src/a b.rs", None));
        assert_eq!(
            resolve("#Rust"),
            place(".specify/memory/stack.md", Some("Rust"))
        );
        assert_eq!(resolve("https://example.com/a"), None);
    }

    #[test]
    fn anchors_are_those_of_github() {
        let anchors =
            |text: &str| -> Vec<String> { headings(text).into_iter().map(|h| h.anchor).collect() };
        assert_eq!(
            anchors("# JS/TS `test` tools!\n## A\n## A\n```\n# no\n```\n### [Web](x.md) app\n"),
            ["jsts-test-tools", "a", "a-1", "web-app"]
        );
    }

    #[test]
    fn a_directory_covers_what_is_in_it() {
        assert!(covers("src/js", "src/js/mod.rs"));
        assert!(covers("src/js.rs", "src/js.rs"));
        assert!(!covers("src/js", "src/js_tests.rs"));
        assert!(!covers("", "src/js.rs"));
    }
}
