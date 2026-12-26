//! One decision record, as it is written.

use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use super::links::{self, Link};
use crate::documents::hidden_lines;
use crate::project::Project;

pub const ADR_DIR: &str = ".specify/memory/adr";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Nobody has decided yet.
    Proposed,
    /// In force.
    Accepted,
    Rejected,
    /// No longer in force, without a successor.
    Deprecated,
    /// Replaced by another record.
    Superseded,
}

impl Status {
    pub const ALL: [Self; 5] = [
        Self::Proposed,
        Self::Accepted,
        Self::Rejected,
        Self::Deprecated,
        Self::Superseded,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Proposed => "proposed",
            Self::Accepted => "accepted",
            Self::Rejected => "rejected",
            Self::Deprecated => "deprecated",
            Self::Superseded => "superseded",
        }
    }

    /// From the first word of a text, in any case.
    fn parse(text: &str) -> Option<Self> {
        let word = text.split_whitespace().next()?;
        let word = word.trim_matches(|c: char| !c.is_alphabetic());
        let is_named = |status: &Self| word.eq_ignore_ascii_case(status.as_str());
        Self::ALL.into_iter().find(is_named)
    }
}

/// A paragraph such as `**Status** Accepted`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// 1-based.
    pub line: usize,
    pub value: String,
    /// The records that it links to, from the root of the project.
    pub records: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Adr {
    /// Such as `ADR-0001`, from the name of the file.
    pub id: String,
    #[serde(skip)]
    pub number: u32,
    pub title: String,
    /// `None` if it is missing or unknown.
    pub status: Option<Status>,
    pub date: Option<String>,
    pub scope: Option<String>,
    /// From the root of the project.
    pub file: String,
    /// Files of other records.
    pub supersedes: Vec<String>,
    pub superseded_by: Vec<String>,
    /// The requirements and design items that it names, without a revision.
    pub requirements: Vec<String>,
    #[serde(skip)]
    pub text: String,
    #[serde(skip)]
    pub links: Vec<Link>,
    #[serde(skip)]
    pub lines: Lines,
}

/// Where the parts are, for findings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lines {
    /// The number in the heading, with its line.
    pub heading: Option<(usize, u32)>,
    pub status: Option<Field>,
    pub supersedes: Option<Field>,
    pub superseded_by: Option<Field>,
    /// The first line that names each of the requirements.
    pub requirements: Vec<usize>,
}

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the pattern is a valid constant")
}

/// `ADR-0007` for 7.
pub fn id(number: u32) -> String {
    format!("ADR-{number:04}")
}

/// The number at the start of a file name such as `0007-some-title.md`.
pub fn number_of(name: &str) -> Option<u32> {
    let stem = name.strip_suffix(".md")?;
    let digits = stem.bytes().take_while(u8::is_ascii_digit).count();
    let is_separate = stem[digits..].is_empty() || stem[digits..].starts_with(['-', '_', '.', ' ']);
    stem[..digits].parse().ok().filter(|_| is_separate)
}

impl Adr {
    // [impl:project-memory/fr-006#1]
    /// Read what `specknit adr` shows. `file` starts at the root of the project.
    pub fn parse(project: &Project, number: u32, file: String, text: String) -> Self {
        static TITLE: LazyLock<Regex> =
            LazyLock::new(|| regex(r"^#\s+(?:(?i:ADR)[- ]?0*(\d+)\s*[—–:.-]*\s*)?(.*\S)"));
        // `**Status** Accepted`, `**Status:** Accepted`, `- **Status**: Accepted`
        static FIELD: LazyLock<Regex> = LazyLock::new(|| {
            regex(
                r"(?i)^\s*(?:[-*+]\s+)?\*\*(status|date|scope|supersedes|superseded by)\s*:?\*\*\s*:?\s*(.*?)\s*$",
            )
        });
        static SECTION: LazyLock<Regex> = LazyLock::new(|| regex(r"^##+\s"));
        static REQUIREMENT: LazyLock<Regex> =
            LazyLock::new(|| regex(r"\b(?:req|dsn):[A-Za-z][A-Za-z0-9_./-]*"));

        let lines: Vec<String> = text.lines().map(str::to_string).collect();
        let hidden = hidden_lines(&lines);
        let visible = || {
            let lines = lines.iter().zip(&hidden).enumerate();
            lines.filter_map(|(at, (line, hidden))| (!hidden).then_some((at + 1, line.as_str())))
        };
        let mut title = None;
        let mut found = Lines::default();
        let (mut date, mut scope) = (None, None);
        for (line, content) in visible().take_while(|(_, line)| !SECTION.is_match(line)) {
            if title.is_none()
                && let Some(m) = TITLE.captures(content)
            {
                title = Some(m[2].to_string());
                let number = m.get(1).and_then(|digits| digits.as_str().parse().ok());
                found.heading = number.map(|number| (line, number));
            }
            let Some(m) = FIELD.captures(content) else {
                continue;
            };
            let targets = links::in_line(&m[2], line).into_iter();
            let targets = targets.filter_map(|link| link.resolve(project, &file));
            let field = Field {
                line,
                value: m[2].to_string(),
                records: targets.map(|t| project.relative(&t.path)).collect(),
            };
            match m[1].to_ascii_lowercase().as_str() {
                "status" => found.status = found.status.or(Some(field)),
                "supersedes" => found.supersedes = found.supersedes.or(Some(field)),
                "superseded by" => found.superseded_by = found.superseded_by.or(Some(field)),
                "date" => date = date.or(Some(field.value)),
                _ => scope = scope.or(Some(field.value)),
            }
        }
        let mut requirements: Vec<String> = Vec::new();
        for (line, content) in visible() {
            for m in REQUIREMENT.find_iter(&links::without_comments(content)) {
                let key = m.as_str().trim_end_matches(['.', '-', '/', '_']);
                if !requirements.iter().any(|known| known == key) {
                    requirements.push(key.to_string());
                    found.requirements.push(line);
                }
            }
        }
        let status = found.status.as_ref();
        let status = status.and_then(|field| Status::parse(&field.value));
        // MADR writes the successor next to the status.
        if status == Some(Status::Superseded) && found.superseded_by.is_none() {
            let field = found.status.clone();
            found.superseded_by = field.filter(|field| !field.records.is_empty());
        }
        let records = |field: &Option<Field>| {
            let records = field.as_ref().map(|field| field.records.clone());
            records.unwrap_or_default()
        };
        Self {
            id: id(number),
            number,
            title: title.unwrap_or_default(),
            status,
            date: date.filter(|value| !value.is_empty()),
            scope: scope.filter(|value| !value.is_empty()),
            file,
            supersedes: records(&found.supersedes),
            superseded_by: records(&found.superseded_by),
            requirements,
            links: links::links(&text),
            text,
            lines: found,
        }
    }

    pub fn status_text(&self) -> &'static str {
        self.status.map_or("unknown status", Status::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Adr {
        let file = format!("{ADR_DIR}/0002-b.md");
        Adr::parse(&Project::at("/project"), 2, file, text.to_string())
    }

    #[test]
    fn fields_are_read_in_every_usual_spelling() {
        for text in [
            "# ADR-0002 — Use B\n\n**Status** Superseded\n\n**Superseded by** [C](0003-c.md)\n",
            "# ADR 2: Use B\n- **Status**: superseded\n- **Superseded by**: [C](0003-c.md)\n",
            "# 2. Use B\n**Status:** Superseded by [ADR-0003](0003-c.md)\n",
        ] {
            let adr = parse(text);
            assert_eq!(adr.status, Some(Status::Superseded), "{text}");
            assert_eq!(adr.superseded_by, [format!("{ADR_DIR}/0003-c.md")]);
            assert!(adr.title.ends_with("Use B"), "{}", adr.title);
        }
    }

    #[test]
    fn a_field_in_the_text_or_a_comment_is_none() {
        let adr = parse("# B\n<!--\n**Status** Accepted\n-->\n## Context\n**Status** Accepted\n");
        assert_eq!(adr.status, None);
        assert_eq!(parse("# B\n**Status** Accepting\n").status, None);
    }

    #[test]
    fn requirements_are_named_once_without_a_revision() {
        let adr = parse(
            "# B\nSee `req:a/fr-001#2`, req:a/fr-001. And dsn:b/fr-2.\n`req:<g>/x`\n<!-- Once req:old/fr-1 -->\n",
        );
        assert_eq!(adr.requirements, ["req:a/fr-001", "dsn:b/fr-2"]);
        assert_eq!(adr.lines.requirements, [2, 2]);
    }

    #[test]
    fn numbers_come_from_the_name_of_the_file() {
        assert_eq!(number_of("0007-a.md"), Some(7));
        assert_eq!(number_of("12.md"), Some(12));
        for name in ["README.md", "7a.md", "0007-a.txt", "-a.md"] {
            assert_eq!(number_of(name), None, "{name}");
        }
    }
}
