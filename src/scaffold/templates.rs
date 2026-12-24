//! Document templates embedded in the binary from `assets/templates/`.
//!
//! flashtrace scans `.specify/`, and parses IDs even inside code fences and
//! HTML comments, so no template may contain a valid ID on a line of its own.

use crate::error::Result;
use crate::files::read_text_optional;
use crate::project::Project;

/// A file installed under `.specify/templates/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Template {
    /// File name, e.g. `spec-template.md`.
    pub name: &'static str,
    pub content: &'static str,
}

macro_rules! template {
    ($name:literal) => {
        Template {
            name: $name,
            content: include_str!(concat!("../../assets/templates/", $name)),
        }
    };
}

pub const CONSTITUTION: Template = template!("constitution-template.md");
pub const SPEC: Template = template!("spec-template.md");
pub const PLAN: Template = template!("plan-template.md");
pub const TASKS: Template = template!("tasks-template.md");
pub const CHECKLIST: Template = template!("checklist-template.md");
pub const EDGES: Template = template!("edges-template.md");
pub const SCENARIOS: Template = template!("scenarios-template.md");
pub const STACK: Template = template!("stack-template.md");
pub const ADR: Template = template!("adr-template.md");
pub const EVIDENCE: Template = template!("evidence-template.md");
pub const INVENTORY: Template = template!("inventory-template.md");

// [impl:project-memory/fr-001#1]
/// Every embedded template. `init` installs them, and creates none of the
/// documents except for the constitution.
pub fn all() -> &'static [Template] {
    &[
        CONSTITUTION,
        SPEC,
        PLAN,
        TASKS,
        CHECKLIST,
        EDGES,
        SCENARIOS,
        STACK,
        ADR,
        EVIDENCE,
        INVENTORY,
    ]
}

// [impl:core/fr-024#1]
/// The template a project uses: `.specify/templates/overrides/<name>`, then
/// `.specify/templates/<name>`, then the embedded one.
pub fn resolve(project: &Project, template: Template) -> Result<String> {
    let dir = project.specify_dir().join("templates");
    for path in [
        dir.join("overrides").join(template.name),
        dir.join(template.name),
    ] {
        if let Some(text) = read_text_optional(&path)? {
            return Ok(text);
        }
    }
    Ok(template.content.to_string())
}

/// Replaces placeholders in one pass, so text that is filled in (such as the
/// user's description) is never searched for placeholders itself.
pub fn render(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    'text: while let Some(c) = rest.chars().next() {
        for (placeholder, value) in values {
            if let Some(after) = rest.strip_prefix(placeholder) {
                out.push_str(value);
                rest = after;
                continue 'text;
            }
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// Whether `text` still holds a `[placeholder]` of `template`, meaning nobody
/// has finished filling it in. Markers that belong in a finished document, such
/// as `[P]`, `[US1]` and Markdown links, do not count.
pub fn has_placeholders(template: &str, text: &str) -> bool {
    let text = without_comments(text);
    placeholders(&without_comments(template)).any(|placeholder| text.contains(placeholder))
}

fn placeholders(template: &str) -> impl Iterator<Item = &str> {
    template.match_indices('[').filter_map(|(start, _)| {
        let end = start + template[start..].find([']', '\n'])? + 1;
        let placeholder = &template[start..end];
        let inner = placeholder.strip_prefix('[')?.strip_suffix(']')?;
        let is_link = template[end..].starts_with('(');
        let is_marker = inner.trim().len() <= 1
            || matches!(inner, "ID" | "P?" | "Story")
            || inner
                .strip_prefix("US")
                .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()));
        (!is_link && !is_marker).then_some(placeholder)
    })
}

pub fn without_comments(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("<!--") {
        out.push_str(before);
        rest = after.split_once("-->").map_or("", |(_, tail)| tail);
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_name_no_spec_kit_command() {
        for template in all() {
            assert!(!template.content.contains("SPECKIT"), "{}", template.name);
        }
    }

    #[test]
    fn render_does_not_touch_filled_in_text() {
        let out = render("[A] and [B]", &[("[A]", "[B]"), ("[B]", "é")]);
        assert_eq!(out, "[B] and é");
    }

    #[test]
    fn placeholders_are_found_until_replaced() {
        let template = "# [NAME]\n<!-- [hint] -->\n- [ ] T1 [P] [US1] see [x.md](x.md)\n";
        assert!(has_placeholders(template, "# [NAME]\n"));
        assert!(!has_placeholders(
            template,
            "# Login\n<!-- [hint] -->\n- [ ] T1 [P] [US1] see [x.md](x.md)\n"
        ));
    }

    #[test]
    fn every_document_template_starts_unfinished() {
        for template in all() {
            let text = template.content;
            assert!(has_placeholders(text, text), "{}", template.name);
        }
    }
}
