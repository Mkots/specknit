//! The text of a new document, filled in from its template.

use std::fs;
use std::path::Path;

use crate::scaffold::templates;

pub fn title_from_slug(slug: &str) -> String {
    let text = slug.replace('-', " ");
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_ascii_uppercase().to_string() + chars.as_str())
        .unwrap_or_default()
}

/// The feature name from the first heading of `spec.md`.
pub fn spec_title(dir: &Path) -> Option<String> {
    let text = fs::read_to_string(dir.join("spec.md")).ok()?;
    let heading = text.lines().find_map(|line| line.strip_prefix("# "))?;
    let title = heading.trim_start_matches("Feature Specification:").trim();
    (!title.is_empty()).then(|| title.to_string())
}

pub fn render(
    template: &str,
    feature: &str,
    group: &str,
    title: &str,
    description: &str,
) -> String {
    let today = jiff::ZonedDateTime::now().date().to_string();
    templates::render(
        template,
        &[
            ("[FEATURE NAME]", title),
            ("[FEATURE]", title),
            ("[###-feature-name]", feature),
            ("[###-feature]", feature),
            ("[DATE]", &today),
            ("<group>", group),
            ("$ARGUMENTS", description),
        ],
    )
}
