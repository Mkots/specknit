//! Which parts of the design documents a task should read.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use crate::documents::hidden_lines;
use crate::error::{Error, Result};
use crate::files;
use crate::project::Project;

/// Lines of a document. The text stays there, to keep the context small.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Section {
    pub file: String,
    /// `None` for text above the first heading and for files that are not
    /// Markdown.
    pub heading: Option<String>,
    pub start_line: usize,
    pub end_line: usize,
}

/// A marker that somebody has to answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Question {
    pub file: String,
    pub line: usize,
    pub text: String,
}

// [impl:context/fr-004#1]
/// The sections of the plan and the contracts that name one of the `words`.
pub fn relevant(project: &Project, dir: &Path, words: &[String]) -> Result<Vec<Section>> {
    let mut files = vec![dir.join("plan.md")];
    collect(&dir.join("contracts"), &mut files)?;
    let mut sections = Vec::new();
    for file in files {
        let Some(bytes) = files::read_optional(&file)? else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        let lines: Vec<String> = text.lines().map(str::to_string).collect();
        let is_markdown = file.extension().is_some_and(|extension| extension == "md");
        let name = project.relative(&file);
        for (heading, start, end) in split(&lines, is_markdown) {
            let named = |line: &String| words.iter().any(|word| mentions(line, word));
            if lines[start..end].iter().any(named) {
                sections.push(Section {
                    file: name.clone(),
                    heading,
                    start_line: start + 1,
                    end_line: end,
                });
            }
        }
    }
    Ok(sections)
}

/// The files below `dir`, sorted. A missing directory has none.
fn collect(dir: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    let entries = match std::fs::read_dir(dir) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        entries => entries.map_err(Error::io("read", dir))?,
    };
    let entries: std::io::Result<Vec<_>> = entries.collect();
    let mut entries = entries.map_err(Error::io("read", dir))?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let kind = entry.file_type().map_err(Error::io("read", dir))?;
        if kind.is_dir() {
            collect(&entry.path(), files)?;
        } else if kind.is_file() {
            files.push(entry.path());
        }
    }
    Ok(())
}

/// Heading, first line and end of each section, without empty lines at the end.
fn split(lines: &[String], is_markdown: bool) -> Vec<(Option<String>, usize, usize)> {
    static HEADING: LazyLock<Regex> = LazyLock::new(|| regex(r"^#{1,6}\s+(.*\S)"));
    let mut sections = vec![(None, 0)];
    if is_markdown {
        for (index, hidden) in hidden_lines(lines).into_iter().enumerate() {
            if let Some(m) = HEADING.captures(&lines[index]).filter(|_| !hidden) {
                sections.push((Some(m[1].to_string()), index));
            }
        }
    }
    let starts: Vec<usize> = sections.iter().map(|section| section.1).collect();
    let ends = starts.iter().skip(1).copied().chain([lines.len()]);
    let sections = sections.into_iter().zip(ends);
    sections
        .map(|((heading, start), end)| {
            let filled = lines[start..end]
                .iter()
                .rposition(|line| !line.trim().is_empty());
            (heading, start, start + filled.map_or(0, |last| last + 1))
        })
        .collect()
}

/// Whether the line has `word` and not only a longer one, such as `FR-0011`
/// for `FR-001`.
pub(crate) fn mentions(line: &str, word: &str) -> bool {
    let part = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_');
    line.match_indices(word).any(|(at, _)| {
        let after = line[at + word.len()..].chars().next();
        let before = line[..at].chars().next_back();
        !after.is_some_and(part) && !before.is_some_and(part)
    })
}

// [impl:context/fr-006#1]
/// The clarification markers in the documents. One that is quoted as code or
/// sits in a comment is text about markers.
pub fn questions(project: &Project, dir: &Path) -> Result<Vec<Question>> {
    static CODE: LazyLock<Regex> = LazyLock::new(|| regex(r"`[^`]*`"));
    let mut questions = Vec::new();
    for name in ["spec.md", "plan.md", "tasks.md"] {
        let file = dir.join(name);
        let Some(text) = files::read_text_optional(&file)? else {
            continue;
        };
        let lines: Vec<String> = text.lines().map(str::to_string).collect();
        for (index, hidden) in hidden_lines(&lines).into_iter().enumerate() {
            let line = &lines[index];
            if !hidden && CODE.replace_all(line, "").contains("NEEDS CLARIFICATION") {
                questions.push(Question {
                    file: project.relative(&file),
                    line: index + 1,
                    text: line.trim().to_string(),
                });
            }
        }
    }
    Ok(questions)
}

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the pattern is a valid constant")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_longer_word_is_another_one() {
        assert!(mentions("see FR-001.", "FR-001"));
        assert!(mentions("`req:login/fr-001#1`", "login/fr-001"));
        assert!(!mentions("see FR-0011", "FR-001"));
        assert!(!mentions("`req:login/fr-001-page#1`", "login/fr-001"));
    }

    #[test]
    fn sections_end_before_the_next_heading() {
        let text = "a\n\n# One\nb\n```\n# no\n```\n\n## Two\n";
        let lines: Vec<String> = text.lines().map(str::to_string).collect();
        let heading = |text: &str| Some(text.to_string());
        assert_eq!(
            split(&lines, true),
            [(None, 0, 1), (heading("One"), 2, 7), (heading("Two"), 8, 9)]
        );
        assert_eq!(split(&lines, false), [(None, 0, 9)]);
        assert_eq!(split(&[], true), [(None, 0, 0)]);
    }
}
