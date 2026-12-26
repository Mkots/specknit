//! `[impact]` in `specknit.toml`: what a change of a file means.
//!
//! The name of a file does not say whether the application uses it. Markdown
//! can be a page of a website or a prompt. So the project can say it, and
//! without that, Markdown in a package counts as a part of the package.

use serde::Serialize;

use crate::approval::Pattern;
use crate::project::CONFIG_FILE;

/// Markdown that is about a package and not a part of it, without the
/// extension.
const ABOUT_A_PACKAGE: [&str; 8] = [
    "agents",
    "changelog",
    "claude",
    "code_of_conduct",
    "contributing",
    "license",
    "readme",
    "security",
];

/// What the project says about its files. The first list that has a file wins,
/// in the order global, runtime, documentation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Settings {
    pub documentation: Vec<Pattern>,
    pub runtime_inputs: Vec<Pattern>,
    pub global_inputs: Vec<Pattern>,
}

/// What a change of a file means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileKind {
    /// Nothing that a test could notice.
    Document,
    /// It belongs to its package.
    Source,
    /// The same, because of a pattern in the settings.
    RuntimeInput(String),
    /// It can matter to everything, because of a pattern in the settings.
    GlobalInput(String),
}

impl FileKind {
    /// The setting that says so, for a message.
    pub fn declaration(&self) -> Option<String> {
        let (list, pattern) = match self {
            Self::Document | Self::Source => return None,
            Self::RuntimeInput(pattern) => ("runtime_inputs", pattern),
            Self::GlobalInput(pattern) => ("global_inputs", pattern),
        };
        Some(format!("impact.{list} has `{pattern}`"))
    }
}

impl Settings {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }

    // [impl:impact-inputs/fr-001#1]
    // [impl:impact-inputs/fr-002#1]
    /// `is_in_package` is only asked if it matters.
    pub fn kind(&self, file: &str, is_in_package: impl FnOnce() -> bool) -> FileKind {
        // Otherwise a change could declare itself harmless.
        if file == CONFIG_FILE {
            return FileKind::Source;
        }
        let find = |list: &[Pattern]| {
            let pattern = list.iter().find(|pattern| pattern.matches(file));
            pattern.map(|pattern| pattern.as_str().to_string())
        };
        if let Some(pattern) = find(&self.global_inputs) {
            FileKind::GlobalInput(pattern)
        } else if let Some(pattern) = find(&self.runtime_inputs) {
            FileKind::RuntimeInput(pattern)
        } else if find(&self.documentation).is_some()
            || is_of_specknit(file)
            || is_markdown(file) && (is_about_a_package(file) || !is_in_package())
        {
            FileKind::Document
        } else {
            FileKind::Source
        }
    }
}

/// Whether a file has the format of a document, whatever it is used for. Such a
/// file has no place for a tag.
pub fn has_form_of_document(file: &str) -> bool {
    is_of_specknit(file) || is_markdown(file)
}

/// Specs and skills are covered by the links of the requirements in them.
fn is_of_specknit(file: &str) -> bool {
    let directories = ["specs/", ".specify/", ".claude/"];
    directories.iter().any(|dir| file.starts_with(dir))
}

fn is_markdown(file: &str) -> bool {
    stem_of_markdown(file).is_some()
}

fn stem_of_markdown(file: &str) -> Option<String> {
    let name = file.rsplit('/').next().unwrap_or(file).to_ascii_lowercase();
    let stem = [".md", ".markdown"]
        .iter()
        .find_map(|end| name.strip_suffix(end));
    stem.map(str::to_string)
}

fn is_about_a_package(file: &str) -> bool {
    stem_of_markdown(file).is_some_and(|stem| ABOUT_A_PACKAGE.contains(&stem.as_str()))
}
