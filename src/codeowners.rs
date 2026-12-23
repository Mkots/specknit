//! Who owns a path, according to the `CODEOWNERS` file of the repository.
//!
//! GitHub and GitLab share the name of the file and little else, so each has
//! its own parser and its own translation of patterns. Owners are what the
//! file says. Whether they exist or may approve anything is not checked.

use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::config;
use crate::project::Project;

/// GitHub does not load a larger file.
const GITHUB_MAX_BYTES: usize = 3 * 1024 * 1024;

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
    pub fn load(project: &Project, settings: &config::Codeowners) -> Option<Self> {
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

/// Resolve `.` and `..` without looking at the file system.
fn normalize(path: &Path) -> PathBuf {
    let mut normal = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                normal.pop();
            }
            part => normal.push(part),
        }
    }
    normal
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

/// The pattern and the rest of a line. Whitespace after a backslash belongs to
/// the pattern.
fn split_pattern(line: &str) -> (&str, &str) {
    let mut previous = ' ';
    for (at, c) in line.char_indices() {
        if c.is_whitespace() && previous != '\\' {
            return (&line[..at], line[at..].trim_start());
        }
        previous = c;
    }
    (line, "")
}

fn literal(c: char) -> String {
    regex::escape(c.encode_utf8(&mut [0; 4]))
}

fn compile(regex: &str) -> Result<Regex, String> {
    Regex::new(&format!("^(?s:{regex})$")).map_err(|_| "the pattern is too long".to_string())
}

/// <https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-code-owners>
mod github {
    use super::{Diagnostic, LazyLock, Regex, Rule, Section, compile, literal, split_pattern};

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
}

/// <https://docs.gitlab.com/user/project/codeowners/reference/>, and
/// `ee/lib/gitlab/code_owners/` in the sources of GitLab for what the
/// documentation leaves open.
mod gitlab {
    use super::{Diagnostic, LazyLock, Regex, Rule, Section, compile, literal, split_pattern};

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
                report(
                    "GitLab ignores this section heading: the closing \"]\" is missing".to_string(),
                );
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
}
