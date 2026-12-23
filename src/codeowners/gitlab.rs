//! GitLab's dialect:
//! <https://docs.gitlab.com/user/project/codeowners/reference/>, and
//! `ee/lib/gitlab/code_owners/` in the sources of GitLab for what the
//! documentation leaves open.

use std::sync::LazyLock;

use regex::Regex;

use super::pattern::{compile, literal, split_pattern};
use super::{Diagnostic, Rule, Section};

/// What GitLab accepts as a heading, also if it reports a mistake in it.
static HEADING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^\^?\[(?<name>.*?)\](?:\[(?<approvals>[\s\d]*)\])?(?<owners>[@\w.\-/\s]*)(?<rest>.*)$",
    )
    .unwrap()
});

const NAME: &str = r"(?:[a-zA-Z0-9_.][a-zA-Z0-9_.\-]*[a-zA-Z0-9_\-]|[a-zA-Z0-9_])";

/// A role, a user or group, or an email address, in this order.
static OWNERS: LazyLock<[Regex; 3]> = LazyLock::new(|| {
    [
        r"(?i)^(@@(?:developer|maintainer|owner)s?)$".to_string(),
        format!(r"(?:^|[^\w@])(@(?:{NAME}/)*{NAME})"),
        r"([^@\s]+@[^@\s]*\w)".to_string(),
    ]
    .map(|regex| Regex::new(&regex).unwrap())
});

// [impl:codeowners/fr-005#1]
pub fn parse(text: &str, diagnostics: &mut Vec<Diagnostic>) -> Vec<Section> {
    // the rules before the first heading are a section without a name
    let mut sections = vec![Section::default()];
    let mut current = 0;
    let mut default_owners = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        let number = index + 1;
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut report = |message: String| {
            diagnostics.push(Diagnostic {
                line: Some(number),
                message,
            });
        };
        if let Some(heading) = HEADING.captures(line) {
            let name = &heading["name"];
            if name.trim().is_empty() {
                report("the section has no name".to_string());
            }
            let approvals = heading.name("approvals");
            if approvals.is_some_and(|number| number.as_str().trim().parse::<u32>().is_err()) {
                report("the number of approvals is not a number".to_string());
            }
            if !heading["rest"].is_empty() {
                report(format!(
                    "GitLab ignores \"{}\" in the section heading",
                    &heading["rest"]
                ));
            }
            default_owners = owners(&heading["owners"], &mut report);
            let same = |section: &Section| {
                let known = section.name.as_ref();
                known.is_some_and(|known| known.to_lowercase() == name.to_lowercase())
            };
            current = sections.iter().position(same).unwrap_or_else(|| {
                sections.push(Section {
                    name: Some(name.to_string()),
                    rules: Vec::new(),
                });
                sections.len() - 1
            });
        } else if line.starts_with('[') || line.starts_with("^[") {
            report("GitLab ignores this section heading: the closing \"]\" is missing".to_string());
        } else {
            let rule = rule(line, number, &default_owners, &mut report);
            let rules = &mut sections[current].rules;
            match rule {
                Ok(rule) => {
                    rules.retain(|earlier| earlier.pattern != rule.pattern);
                    rules.push(rule);
                }
                Err(message) => report(message),
            }
        }
    }
    sections
}

fn rule(
    line: &str,
    number: usize,
    default_owners: &[String],
    report: &mut impl FnMut(String),
) -> Result<Rule, String> {
    let (pattern, rest) = split_pattern(line);
    let (exclusion, pattern) = match pattern.strip_prefix('!') {
        Some(pattern) => (true, pattern),
        None => (false, pattern),
    };
    let pattern = normalize(pattern);
    let regex = translate(&pattern)
        .ok_or("the pattern matches nothing: \"[\" or \"\\\" is not finished")?;
    let regex = compile(&regex)?;
    let owners = match (exclusion, rest) {
        (true, _) => Vec::new(),
        (false, "") => default_owners.to_vec(),
        (false, rest) => owners(rest, report),
    };
    if owners.is_empty() && !exclusion {
        report("the rule has no owners".to_string());
    }
    Ok(Rule {
        pattern,
        regex,
        exclusion,
        owners,
        line: number,
    })
}

/// GitLab takes what looks like an owner and ignores the rest.
fn owners(text: &str, report: &mut impl FnMut(String)) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        let owner = OWNERS.iter().find_map(|regex| regex.captures(word));
        match owner {
            Some(owner) if !found.iter().any(|known| *known == owner[1]) => {
                found.push(owner[1].to_string());
            }
            Some(_) => {}
            None => report(format!(
                "GitLab ignores \"{word}\", expected @user, @group, @@role or an email address"
            )),
        }
    }
    found
}

/// The pattern that GitLab matches against the path with a leading slash.
fn normalize(pattern: &str) -> String {
    if pattern == "*" {
        return "/**/*".to_string();
    }
    let mut normal = String::new();
    if !pattern.starts_with('/') {
        normal += "/**/";
    }
    let unescaped = pattern
        .strip_prefix('\\')
        .filter(|rest| rest.starts_with('#'));
    let mut chars = unescaped.unwrap_or(pattern).chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.next_if(|c| c.is_whitespace()).is_some() {
            normal.push(' ');
        } else {
            normal.push(c);
        }
    }
    if normal.ends_with('/') {
        normal += "**/*";
    }
    normal
}

/// Ruby's `File.fnmatch` with `FNM_PATHNAME` and `FNM_DOTMATCH` as a
/// regular expression for a path without the leading slash. `None` if
/// something is not finished, which never matches.
fn translate(pattern: &str) -> Option<String> {
    let mut regex = String::new();
    let segments: Vec<&str> = pattern.strip_prefix('/')?.split('/').collect();
    for (index, segment) in segments.iter().enumerate() {
        let last = index + 1 == segments.len();
        if *segment == "**" && !last {
            regex += "(?:.*/)?";
            continue;
        }
        regex += &translate_segment(segment)?;
        if !last {
            regex.push('/');
        }
    }
    Some(regex)
}

fn translate_segment(segment: &str) -> Option<String> {
    let mut regex = String::new();
    let mut chars = segment.chars();
    while let Some(c) = chars.next() {
        regex += &match c {
            '*' => "[^/]*".to_string(),
            '?' => "[^/]".to_string(),
            '\\' => literal(chars.next()?),
            '[' => character_class(&mut chars)?,
            c => literal(c),
        };
    }
    Some(regex)
}

/// The rest of `[a-z]`, `[!a-z]` or `[^a-z]`.
fn character_class(chars: &mut std::str::Chars) -> Option<String> {
    let negated = chars.as_str().starts_with(['!', '^']);
    if negated {
        chars.next();
    }
    let mut ranges = String::new();
    loop {
        let from = match chars.next()? {
            ']' => break,
            '\\' => chars.next()?,
            c => c,
        };
        let rest = chars.as_str();
        let is_range = rest.starts_with('-') && !rest.starts_with("-]");
        let to = if is_range {
            chars.next();
            match chars.next()? {
                '\\' => chars.next()?,
                c => c,
            }
        } else {
            from
        };
        if from <= to {
            ranges += &format!("\\x{{{:x}}}-\\x{{{:x}}}", u32::from(from), u32::from(to));
        }
    }
    Some(match (negated, ranges.is_empty()) {
        (true, _) => format!("[^/{ranges}]"),
        (false, false) => format!("[{ranges}&&[^/]]"),
        // nothing is in an empty class
        (false, true) => "[a&&b]".to_string(),
    })
}
