//! The number, the slug and the ID group of a new feature.
//!
//! Everything here only reads. The caller holds the lock until it has created
//! the directory.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::ident;
use crate::project::features;

/// Keeps paths short enough for Windows.
const MAX_SLUG_LEN: usize = 60;

pub fn next_number(specs: &Path) -> Result<u64> {
    let features = features::feature_groups(specs).map_err(Error::io("read", specs))?;
    let highest = features
        .iter()
        .filter_map(|feature| number_of(feature.dir.file_name()?.to_str()?))
        .max();
    Ok(highest.unwrap_or(0).saturating_add(1))
}

/// The sequential number of a directory name; timestamps are not numbers.
fn number_of(name: &str) -> Option<u64> {
    let (digits, rest) = name.split_once('-')?;
    let is_number = |text: &str| text.bytes().all(|b| b.is_ascii_digit());
    let is_timestamp = digits.len() == 8
        && rest
            .split_once('-')
            .is_some_and(|(time, _)| time.len() == 6 && is_number(time));
    if digits.len() < 3 || !is_number(digits) || is_timestamp {
        return None;
    }
    digits.parse().ok()
}

// [impl:core/fr-018#1]
/// A name the user chose is used as it is, or refused.
pub fn requested_slug(specs: &Path, name: &str) -> Result<(String, String)> {
    let slug = join_words(&words(name));
    if slug.is_empty() {
        return Err(Error::usage(format!(
            "the short name \"{name}\" has no letters or digits"
        )));
    }
    let group = group_for(&slug)?;
    match owner(specs, &group)? {
        None => Ok((slug, group)),
        Some(dir) => Err(Error::usage(format!(
            "the ID group \"{group}\" already belongs to specs/{}; choose another --short-name",
            dir.file_name().unwrap_or_default().to_string_lossy()
        ))),
    }
}

/// A name taken from the description gets a number if its group is taken.
pub fn derived_slug(specs: &Path, description: &str) -> Result<(String, String)> {
    let all = words(description);
    let mut chosen: Vec<String> = all
        .iter()
        .filter(|word| word.len() > 2 && !STOP_WORDS.contains(&word.as_str()))
        .take(3)
        .cloned()
        .collect();
    if chosen.is_empty() {
        chosen = all.into_iter().take(3).collect();
    }
    let base = join_words(&chosen);
    if base.is_empty() {
        return Err(Error::usage(
            "cannot derive a name from the description; pass --short-name with ASCII letters",
        ));
    }
    for n in 1u32.. {
        let slug = match n {
            1 => base.clone(),
            _ => format!("{base}-{n}"),
        };
        let group = group_for(&slug)?;
        if owner(specs, &group)?.is_none() {
            return Ok((slug, group));
        }
    }
    unreachable!("there are fewer features than numbers")
}

/// All words of a text as one short name. Empty without letters or digits.
pub fn slug(text: &str) -> String {
    join_words(&words(text))
}

fn group_for(slug: &str) -> Result<String> {
    ident::group_for_slug(slug).map_err(|error| Error::usage(error.to_string()))
}

fn owner(specs: &Path, group: &str) -> Result<Option<PathBuf>> {
    features::group_owner(specs, group).map_err(Error::io("read", specs))
}

/// Words that say nothing about a feature: Spec Kit's list, and its Russian
/// counterpart as it looks once transliterated.
const STOP_WORDS: &[&str] = &[
    "the", "for", "with", "from", "are", "was", "were", "been", "being", "have", "has", "had",
    "does", "did", "will", "would", "should", "could", "can", "may", "might", "must", "shall",
    "this", "that", "these", "those", "your", "our", "their", "want", "need", "add", "get", "set",
    "and", "chto", "chtoby", "dlya", "pri", "ili", "kak", "eto", "etot", "nado", "nuzhno",
    "nuzhna", "nuzhen", "khochu", "mozhno", "dolzhen", "dolzhna", "dolzhny", "dobavit", "sdelat",
    "moy", "nash", "ego", "ikh", "bez", "pod", "nad",
];

/// Lower-case ASCII words. flashtrace silently ignores IDs with other letters,
/// so Cyrillic is transliterated and anything else separates words.
fn words(text: &str) -> Vec<String> {
    let mut ascii = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        match transliterate(c) {
            Some(latin) => ascii.push_str(latin),
            None if c.is_ascii_alphanumeric() => ascii.push(c),
            None if matches!(c, '\'' | '’') => {}
            None => ascii.push(' '),
        }
    }
    ascii.split_whitespace().map(str::to_string).collect()
}

// [impl:core/fr-019#1]
fn transliterate(c: char) -> Option<&'static str> {
    Some(match c {
        'а' => "a",
        'б' => "b",
        'в' => "v",
        'г' | 'ґ' => "g",
        'д' => "d",
        'е' | 'ё' | 'э' => "e",
        'є' => "ye",
        'ж' => "zh",
        'з' => "z",
        'и' | 'і' => "i",
        'ї' => "yi",
        'й' | 'ы' => "y",
        'к' => "k",
        'л' => "l",
        'м' => "m",
        'н' => "n",
        'о' => "o",
        'п' => "p",
        'р' => "r",
        'с' => "s",
        'т' => "t",
        'у' | 'ў' => "u",
        'ф' => "f",
        'х' => "kh",
        'ц' => "ts",
        'ч' => "ch",
        'ш' => "sh",
        'щ' => "shch",
        'ъ' | 'ь' => "",
        'ю' => "yu",
        'я' => "ya",
        _ => return None,
    })
}

/// Joins words with `-`, leaving out those that would make the slug too long.
fn join_words(words: &[String]) -> String {
    let mut slug = String::new();
    for word in words {
        if slug.is_empty() {
            slug.push_str(&word[..word.len().min(MAX_SLUG_LEN)]);
        } else if slug.len() + 1 + word.len() <= MAX_SLUG_LEN {
            slug.push('-');
            slug.push_str(word);
        } else {
            break;
        }
    }
    slug
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slug_of(description: &str) -> String {
        derived_slug(Path::new("does-not-exist"), description)
            .unwrap()
            .0
    }

    #[test]
    fn slugs_keep_the_first_meaningful_words() {
        assert_eq!(
            slug_of("Add a login with email and password"),
            "login-email-password"
        );
        assert_eq!(slug_of("2FA for admins"), "2fa-admins");
        assert_eq!(slug_of("to do"), "to-do");
        assert_eq!(slug_of("User's profile"), "users-profile");
    }

    #[test]
    fn russian_descriptions_give_ascii_slugs() {
        assert_eq!(slug_of("Добавить вход по паролю"), "vkhod-parolyu");
        assert_eq!(slug_of("Экспорт отчётов"), "eksport-otchetov");
    }

    #[test]
    fn a_description_without_usable_letters_is_refused() {
        assert!(derived_slug(Path::new("does-not-exist"), "登录 !!").is_err());
    }

    #[test]
    fn long_words_do_not_make_long_slugs() {
        assert!(slug_of(&"x".repeat(500)).len() <= MAX_SLUG_LEN);
    }

    #[test]
    fn timestamps_are_not_feature_numbers() {
        assert_eq!(number_of("007-login"), Some(7));
        assert_eq!(number_of("1234-login"), Some(1234));
        assert_eq!(number_of("20260319-143022-login"), None);
        assert_eq!(number_of("01-login"), None);
        assert_eq!(number_of("login"), None);
    }
}
