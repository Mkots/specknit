//! Who owns a path, according to the `CODEOWNERS` file of the repository.
//!
//! GitHub and GitLab share the name of the file and little else, so each has
//! its own parser and its own translation of patterns. Owners are what the
//! file says. Whether they exist or may approve anything is not checked.

mod github;
mod gitlab;
mod pattern;

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::files::normalize;
use crate::project::Project;

/// GitHub does not load a larger file.
const GITHUB_MAX_BYTES: usize = 3 * 1024 * 1024;

/// Whether and how owners are looked up. [`crate::config`] resolves it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Settings {
    pub enabled: bool,
    /// Always set when `enabled` is.
    pub format: Option<Format>,
    /// Relative to the root of the repository. Without it, the platform's
    /// locations are searched.
    pub path: Option<String>,
}

/// The platform whose syntax and search order apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Github,
    Gitlab,
}

impl Format {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Github => "github",
            Self::Gitlab => "gitlab",
        }
    }

    // [impl:codeowners/fr-002#1]
    /// Where the platform looks for the file. The first one counts.
    fn locations(self) -> [&'static str; 3] {
        match self {
            Self::Github => [".github/CODEOWNERS", "CODEOWNERS", "docs/CODEOWNERS"],
            Self::Gitlab => ["CODEOWNERS", "docs/CODEOWNERS", ".gitlab/CODEOWNERS"],
        }
    }
}

/// The file behind the owners of a report, and what is wrong with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Source {
    pub format: Format,
    /// Relative to the root of the repository; `None` when there is no file.
    pub file: Option<String>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Something in the file that has no effect, or not the intended one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    /// 1-based; `None` when it is about the whole file.
    pub line: Option<usize>,
    pub message: String,
}

impl Source {
    /// The diagnostics, each with its place.
    pub fn warnings(&self) -> impl Iterator<Item = String> {
        self.diagnostics.iter().map(|diagnostic| {
            let file = self.file.as_deref().unwrap_or("CODEOWNERS");
            let line = diagnostic
                .line
                .map_or(String::new(), |line| format!(":{line}"));
            format!("{file}{line}: {}", diagnostic.message)
        })
    }
}

/// Who owns one path. There is at least one entry with at least one owner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Ownership {
    /// The path that was looked up, relative to the root of the repository.
    pub path: String,
    pub entries: Vec<Entry>,
}

/// The rule that decided, one for each GitLab section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    /// GitLab only; left out for rules outside of a section.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    pub owners: Vec<String>,
    /// Line of the rule in the file.
    pub line: usize,
}

/// The parsed file.
#[derive(Debug)]
pub struct Codeowners {
    root: PathBuf,
    pub source: Source,
    /// One section without a name for GitHub.
    sections: Vec<Section>,
}

#[derive(Debug, Default)]
struct Section {
    name: Option<String>,
    rules: Vec<Rule>,
}

#[derive(Debug)]
struct Rule {
    /// Normalized, to find a repeated GitLab rule.
    pattern: String,
    regex: Regex,
    /// GitLab only: takes the path out of the section.
    exclusion: bool,
    owners: Vec<String>,
    line: usize,
}

impl Codeowners {
    /// `None` when the project does not want the lookup. Problems with the
    /// file are diagnostics, never errors.
    pub fn load(project: &Project, settings: &Settings) -> Option<Self> {
        let format = settings.format.filter(|_| settings.enabled)?;
        let root = normalize(&std::path::absolute(project.repository_root()).ok()?);
        let mut diagnostics = Vec::new();
        let (file, text) = match read(&root, format, settings.path.as_deref()) {
            Ok((file, text)) => (Some(file), text),
            Err((file, message)) => {
                diagnostics.push(Diagnostic {
                    line: None,
                    message,
                });
                (file, String::new())
            }
        };
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let sections = match format {
            Format::Github => github::parse(text, &mut diagnostics),
            Format::Gitlab => gitlab::parse(text, &mut diagnostics),
        };
        Some(Self {
            root,
            source: Source {
                format,
                file,
                diagnostics,
            },
            sections,
        })
    }

    /// The owners of `file`, which is relative to the absolute path `base`.
    pub fn of(&self, base: &Path, file: &str) -> Option<Ownership> {
        let path = normalize(&base.join(file));
        let path = path.strip_prefix(&self.root).ok()?;
        let parts: Vec<_> = path.iter().map(|part| part.to_string_lossy()).collect();
        let path = parts.join("/");
        let entries: Vec<Entry> = self
            .sections
            .iter()
            .filter_map(|section| section.owners(&path))
            .collect();
        (!entries.is_empty()).then_some(Ownership { path, entries })
    }
}

impl Section {
    fn owners(&self, path: &str) -> Option<Entry> {
        let mut matching = self
            .rules
            .iter()
            .rev()
            .filter(|rule| rule.regex.is_match(path));
        let last = matching.next()?;
        // an exclusion also wins over the rules after it
        if last.exclusion || last.owners.is_empty() || matching.any(|rule| rule.exclusion) {
            return None;
        }
        Some(Entry {
            section: self.name.clone(),
            owners: last.owners.clone(),
            line: last.line,
        })
    }
}

/// The name and the text of the file, or the name if there is one and what is
/// wrong.
fn read(
    root: &Path,
    format: Format,
    configured: Option<&str>,
) -> Result<(String, String), (Option<String>, String)> {
    let file = match configured {
        Some(file) => file,
        None => format
            .locations()
            .into_iter()
            .find(|file| root.join(file).is_file())
            .ok_or_else(|| {
                let places = format.locations().join(", ");
                (None, format!("there is no such file; searched {places}"))
            })?,
    };
    let fail = |message: String| (Some(file.to_string()), message);
    let cannot_read = |error: std::io::Error| match error.kind() {
        ErrorKind::NotFound => fail("the file does not exist".to_string()),
        _ => fail(format!("cannot read the file: {error}")),
    };
    let real = root.join(file).canonicalize().map_err(cannot_read)?;
    let real_root = root.canonicalize().map_err(cannot_read)?;
    if !real.starts_with(real_root) {
        return Err(fail("the link leads out of the repository".to_string()));
    }
    let bytes = std::fs::read(real).map_err(cannot_read)?;
    if format == Format::Github && bytes.len() >= GITHUB_MAX_BYTES {
        return Err(fail(
            "GitHub ignores the file because it is not smaller than 3 MB".to_string(),
        ));
    }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Ok((file.to_string(), text))
}
