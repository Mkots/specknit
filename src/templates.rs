//! Document templates embedded in the binary from `assets/templates/`.
//!
//! flashtrace scans `.specify/`, and parses IDs even inside code fences and
//! HTML comments, so no template may contain a valid ID on a line of its own.

/// A file installed under `.specify/templates/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Template {
    /// File name, e.g. `spec-template.md`.
    pub name: &'static str,
    pub content: &'static str,
}

/// Every embedded template.
pub fn all() -> &'static [Template] {
    &[]
}
