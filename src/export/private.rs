//! Names by which the studied application could be recognized.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;

use super::{Document, Finding};
use crate::memory::links::decoded;

/// A name to search for, in any case and with any separators.
pub struct Name {
    text: String,
    pattern: Regex,
}

impl Name {
    /// `None` if there is nothing to search for.
    pub fn new(text: &str) -> Option<Self> {
        let words: Vec<String> = text
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(regex::escape)
            .collect();
        if words.is_empty() {
            return None;
        }
        let mut pattern = words.join(r"[\W_]{0,3}");
        // A short name is part of many words.
        if text.chars().filter(|c| c.is_alphanumeric()).count() < 4 {
            pattern = format!(r"(?:^|[\W_]){pattern}(?:$|[\W_])");
        }
        Some(Self {
            text: text.to_string(),
            pattern: Regex::new(&format!("(?i){pattern}")).ok()?,
        })
    }
}

/// The paths and identifiers in the evidence of the ledger: everything in
/// backticks that is no ordinary word.
pub fn identifiers(evidence: &str) -> Vec<String> {
    static CODE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"`([^`]+)`").expect("the pattern is a valid constant"));
    static PLACE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?::\d+(?:[:-]\d+)*|#L\d+(?:-L?\d+)?)$")
            .expect("the pattern is a valid constant")
    });
    let mut found = Vec::new();
    for m in CODE.captures_iter(evidence) {
        let name = PLACE.replace(m[1].trim(), "").into_owned();
        let is_word = name.chars().all(|c| c.is_lowercase() || c == ' ');
        if is_word || name.chars().filter(|c| c.is_alphanumeric()).count() < 4 {
            continue;
        }
        // The file alone gives it away as well, unless everybody has one.
        let file = name.rsplit('/').next().unwrap_or_default();
        let is_common = ["index", "readme", "main", "page", "package", "mod", "lib"].contains(
            &file
                .split('.')
                .next()
                .unwrap_or_default()
                .to_lowercase()
                .as_str(),
        );
        if name.contains('/') && file.contains('.') && !is_common {
            found.push(file.to_string());
        }
        found.push(name);
    }
    found
}

// [impl:export/fr-004#1]
/// Every place with one of the names, in the paths and in the text. Markup,
/// escapes and invisible characters inside of a name do not hide it.
pub fn search(documents: &[Document], names: &[Name]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for document in documents {
        for name in names {
            if name.pattern.is_match(&decoded(&document.path)) {
                let text = &name.text;
                let message = format!("the name of the file contains \"{text}\"");
                findings.push(Finding::file(&document.path, message));
            }
            let text = &document.text;
            let mut lines = BTreeSet::new();
            for text in [text.clone(), decoded(text), bare(text)] {
                for found in name.pattern.find_iter(&text) {
                    // a short name starts with the character before it
                    let skipped = found.as_str().chars().take_while(|c| !c.is_alphanumeric());
                    let start = found.start() + skipped.map(char::len_utf8).sum::<usize>();
                    lines.insert(text[..start].matches('\n').count() + 1);
                }
            }
            findings.extend(lines.into_iter().map(|line| Finding {
                file: document.path.clone(),
                line: Some(line),
                message: format!("it contains \"{}\"", name.text),
            }));
        }
    }
    findings
}

/// The text without what a reader does not see.
fn bare(text: &str) -> String {
    static TAG: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"</?[A-Za-z][^<>\n]*>").expect("the pattern is a valid constant")
    });
    let text = TAG.replace_all(text, "");
    let is_hidden =
        |c: char| matches!(c, '*' | '_' | '`' | '~' | '\\') || super::form::is_invisible(c);
    text.chars().filter(|c| !is_hidden(*c)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(name: &str, text: &str) -> Vec<Option<usize>> {
        let document = Document {
            path: "a.md".to_string(),
            source: "a.md".to_string(),
            text: text.to_string(),
        };
        let found = search(&[document], &[Name::new(name).unwrap()]);
        found.into_iter().map(|finding| finding.line).collect()
    }

    #[test]
    fn a_name_is_found_in_every_spelling() {
        for text in [
            "ACME Shop",
            "acme-shop",
            "getAcmeShopUser",
            "acme\nshop",
            "Ac**me** Shop",
            "acme%20shop",
            "ac\u{200b}me shop",
            "ac<b>me</b>shop",
            "<!-- acme.shop -->",
        ] {
            assert_eq!(lines("Acme Shop", text), [Some(1)], "{text}");
        }
        assert_eq!(lines("Acme Shop", "a\nb\nacmeshop"), [Some(3)]);
        assert!(lines("Acme Shop", "a shop").is_empty());
    }

    #[test]
    fn a_short_name_is_a_word_of_its_own() {
        assert_eq!(lines("Go", "to\ngo!"), [Some(2)]);
        assert!(lines("Go", "a good category").is_empty());
    }

    #[test]
    fn identifiers_are_what_is_quoted_as_code() {
        let evidence = "`apps/web/src/sign-up.tsx:12-40`, `minLength`, `password`, `a/index.ts`";
        assert_eq!(
            identifiers(evidence),
            [
                "sign-up.tsx",
                "apps/web/src/sign-up.tsx",
                "minLength",
                "a/index.ts"
            ]
        );
    }
}
