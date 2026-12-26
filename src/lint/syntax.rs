//! What a line of Markdown is, or was meant to be.
//!
//! Nothing here knows about findings: these functions tell text that
//! flashtrace understands from text that only looks like it.

use std::sync::LazyLock;

use regex::Regex;

use crate::ident::Id;

/// Kinds that mark a text as an attempted ID even when the rest is broken.
const KNOWN_KINDS: [&str; 4] = ["req", "dsn", "impl", "test"];

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the pattern is a valid constant")
}

pub static HEADING: LazyLock<Regex> = LazyLock::new(|| regex(r"^#{1,6}\s"));
pub static BULLET: LazyLock<Regex> = LazyLock::new(|| regex(r"^\s*[-*+]\s+\S"));
// [impl:core/fr-005#1]
/// A keyword line in any spelling: indented, a bullet, bold, wrong case.
pub static KEYWORD: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"^\s*(?:[-*+]\s+)?[*_`]{0,3}(?i:(?P<name>needs|covers|tags))[*_`]{0,3}\s*:[*_`]{0,3}(?P<entries>.*)$",
    )
});
/// `- **FR-001**: ...`, `#### FR-001: ...` and `**FR-001**: ...`.
pub static REQUIREMENT: LazyLock<Regex> = LazyLock::new(|| {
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

pub fn canonical_keyword(name: &str) -> &'static str {
    match name.to_ascii_lowercase().as_str() {
        "needs" => "Needs",
        "covers" => "Covers",
        _ => "Tags",
    }
}

/// Whether the text after an oddly spelled keyword reads as its entries, so
/// that prose such as "tags: see the glossary below" is left alone.
pub fn is_reference_list(entries: &str) -> bool {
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
pub fn id_on_its_own(line: &str) -> Option<&str> {
    let start = LINE_MARKER.find(line).map_or(0, |marker| marker.end());
    let text = line[start..]
        .trim()
        .trim_matches(|c| matches!(c, '*' | '`' | '[' | ']'))
        .trim();
    looks_like_id(text).then_some(text)
}

// [impl:core/fr-006#1]
/// Explains a line that was meant as a forwarding but is not one.
pub fn malformed_forward(line: &str) -> Option<String> {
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
}
