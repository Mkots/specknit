//! GitHub's dialect:
//! <https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-code-owners>

use std::sync::LazyLock;

use regex::Regex;

use super::pattern::{compile, literal, split_pattern};
use super::{Diagnostic, Rule, Section};

/// A user, a team or an email address.
static OWNER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(@[A-Za-z0-9][\w-]*(/[\w.-]+)?|[^\s@]+@[^\s@]+\.[^\s@]*\w)$").unwrap()
});

/// GitHub skips a line that has any mistake.
pub fn parse(text: &str, diagnostics: &mut Vec<Diagnostic>) -> Vec<Section> {
    let mut section = Section::default();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match rule(line, index + 1) {
            Ok(rule) => section.rules.push(rule),
            Err(message) => diagnostics.push(Diagnostic {
                line: Some(index + 1),
                message: format!("GitHub skips this line: {message}"),
            }),
        }
    }
    vec![section]
}

// [impl:codeowners/fr-004#1]
fn rule(line: &str, number: usize) -> Result<Rule, String> {
    let (pattern, rest) = split_pattern(line);
    let regex = compile(&translate(pattern)?)?;
    let owners: Vec<String> = rest
        .split_whitespace()
        .take_while(|word| !word.starts_with('#'))
        .map(str::to_string)
        .collect();
    if let Some(wrong) = owners.iter().find(|owner| !OWNER.is_match(owner)) {
        return Err(format!(
            "\"{wrong}\" is not an owner, expected @user, @org/team or an email address"
        ));
    }
    Ok(Rule {
        pattern: pattern.to_string(),
        regex,
        exclusion: false,
        owners,
        line: number,
    })
}

/// A gitignore pattern as a regular expression for a path without a
/// leading slash.
fn translate(pattern: &str) -> Result<String, String> {
    for (start, reason) in [
        ("!", "a pattern cannot be negated with \"!\""),
        ("\\#", "a \"#\" at the start cannot be escaped"),
    ] {
        if pattern.starts_with(start) {
            return Err(reason.to_string());
        }
    }
    if pattern.contains(['[', ']']) {
        return Err("\"[ ]\" is not supported in a pattern".to_string());
    }
    if pattern.contains("***") {
        return Err("a pattern cannot have more than two \"*\" in a row".to_string());
    }

    let (anchored, path) = match pattern.strip_prefix('/') {
        Some(path) => (true, path),
        None => (false, pattern),
    };
    let (directory, path) = match path.strip_suffix('/') {
        Some(path) => (true, path),
        None => (false, path),
    };
    let segments: Vec<&str> = path.split('/').collect();
    let mut regex = String::new();
    // a slash in the middle anchors the pattern as well
    if !anchored && segments.len() == 1 {
        regex += "(?:.*/)?";
    }
    let last = segments.len() - 1;
    for (index, segment) in segments.iter().enumerate() {
        match *segment {
            "**" if index < last => {
                regex += "(?:.*/)?";
                continue;
            }
            "**" => regex += ".+",
            "*" => regex += "[^/]+",
            segment => regex += &translate_segment(segment)?,
        }
        if index < last {
            regex.push('/');
        }
    }
    regex += match (directory, segments[last]) {
        (true, _) => "/.*",
        // `docs/*` covers the files in docs/ and nothing below
        (false, "*") => "",
        // the name of a directory covers what is in it
        (false, _) => "(?:/.*)?",
    };
    Ok(regex)
}

fn translate_segment(segment: &str) -> Result<String, String> {
    let mut regex = String::new();
    let mut chars = segment.chars();
    while let Some(c) = chars.next() {
        regex += &match c {
            '*' => "[^/]*".to_string(),
            '?' => "[^/]".to_string(),
            '\\' => literal(
                chars
                    .next()
                    .ok_or("there is nothing after the last backslash")?,
            ),
            c => literal(c),
        };
    }
    Ok(regex)
}
