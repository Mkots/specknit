//! The feature lifecycle: `feature new`, `feature status`, `plan setup` and
//! `tasks setup`.

use std::env::VarError;
use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use crate::error::{Error, Result};
use crate::files;
use crate::ident;
use crate::output::Report;
use crate::project::Project;
use crate::templates::{self, Template};

/// Overrides the active feature, as in Spec Kit.
const FEATURE_ENV: &str = "SPECIFY_FEATURE_DIRECTORY";
/// Keeps paths short enough for Windows.
const MAX_SLUG_LEN: usize = 60;

/// What a feature directory may hold. Directories count once they have content.
const ARTIFACTS: [&str; 8] = [
    "spec.md",
    "plan.md",
    "research.md",
    "data-model.md",
    "quickstart.md",
    "contracts/",
    "tasks.md",
    "checklists/",
];

/// The skill to run next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NextStep {
    Specify,
    Clarify,
    Plan,
    Tasks,
    Implement,
    Converge,
}

impl NextStep {
    pub fn skill(self) -> &'static str {
        match self {
            Self::Specify => "/specknit-specify",
            Self::Clarify => "/specknit-clarify",
            Self::Plan => "/specknit-plan",
            Self::Tasks => "/specknit-tasks",
            Self::Implement => "/specknit-implement",
            Self::Converge => "/specknit-converge",
        }
    }
}

/// The active feature and where it stands: the `--json` output of every command here.
/// Paths are relative to the project root and use forward slashes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FeatureReport {
    /// Name of the feature directory, e.g. `001-login`.
    pub feature: String,
    /// ID group of the feature's requirements, e.g. `login`.
    pub group: String,
    pub feature_directory: String,
    pub spec_file: String,
    /// Present even while the file does not exist, like `tasks_file`.
    pub plan_file: String,
    pub tasks_file: String,
    pub artifacts: Vec<String>,
    pub next_step: NextStep,
    /// Only for `plan setup` and `tasks setup`: false if the file was there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created: Option<bool>,
}

impl Report for FeatureReport {
    fn text(&self) -> String {
        let mut text = format!(
            "Feature    {}\nID group   {}\nArtifacts  {}\nNext step  {}",
            self.feature_directory,
            self.group,
            self.artifacts.join(", "),
            self.next_step.skill()
        );
        match self.created {
            Some(true) => text.push_str("\nThe file was created from its template."),
            Some(false) => text.push_str("\nThe file already exists and was left alone."),
            None => {}
        }
        text
    }
}

// [impl:core/fr-017#1]
/// Creates the next feature directory with its `spec.md` and makes it active.
pub fn new(
    project: &Project,
    description: &str,
    short_name: Option<&str>,
) -> Result<FeatureReport> {
    // One line, so that no line of the description can be read as an ID.
    let description = description.split_whitespace().collect::<Vec<_>>().join(" ");
    if description.is_empty() {
        return Err(Error::usage("the feature description is empty"));
    }
    // Different names can share a number or a group (`2fa` and `f-2fa`), so
    // choosing them, creating the directory and activating it are one step.
    let _lock = lock(project)?;
    let specs = project.specs_dir();
    let (slug, group) = match short_name {
        Some(name) => requested_slug(&specs, name)?,
        None => derived_slug(&specs, &description)?,
    };
    let template = templates::resolve(project, templates::SPEC)?;

    let feature = format!("{:03}-{slug}", next_number(&specs)?);
    let dir = specs.join(&feature);
    // Refuse a bad destination before the first change.
    files::target(project.root(), &project.feature_json())?;

    let title = if description.chars().count() <= 80 {
        description.clone()
    } else {
        title_from_slug(&slug)
    };
    let text = render(&template, &feature, &group, &title, &description);
    files::create_dir_with(project.root(), &dir, "spec.md", &text)?;
    set_active(project, &feature)?;
    status_of(project, &dir)
}

// [impl:core/fr-020#1]
/// Waits for other `feature new` calls in this project. Released on drop; the
/// empty file stays, since removing it would let two callers lock two files.
fn lock(project: &Project) -> Result<File> {
    let path = files::target(project.root(), &project.specify_dir().join("feature.lock"))?;
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(Error::io("open", &path))?;
    file.lock().map_err(Error::io("lock", &path))?;
    Ok(file)
}

/// The state of the active feature.
pub fn status(project: &Project) -> Result<FeatureReport> {
    status_of(project, &active_dir(project)?)
}

/// Creates `plan.md` for the active feature. An existing file is kept.
pub fn plan_setup(project: &Project) -> Result<FeatureReport> {
    setup(
        project,
        "plan.md",
        templates::PLAN,
        "spec.md",
        NextStep::Specify,
    )
}

/// Creates `tasks.md` for the active feature. An existing file is kept.
pub fn tasks_setup(project: &Project) -> Result<FeatureReport> {
    setup(
        project,
        "tasks.md",
        templates::TASKS,
        "plan.md",
        NextStep::Plan,
    )
}

// [impl:core/fr-021#1]
fn setup(
    project: &Project,
    file: &str,
    template: Template,
    prerequisite: &str,
    prerequisite_step: NextStep,
) -> Result<FeatureReport> {
    let dir = active_dir(project)?;
    let current = status_of(project, &dir)?;
    if !dir.join(prerequisite).is_file() {
        return Err(Error::usage(format!(
            "{}/{prerequisite} does not exist; run {} first",
            current.feature_directory,
            prerequisite_step.skill()
        )));
    }
    let path = dir.join(file);
    let mut created = !path.try_exists().map_err(Error::io("read", &path))?;
    if created {
        let template = templates::resolve(project, template)?;
        let title = spec_title(&dir).unwrap_or_else(|| title_from_slug(&current.group));
        let text = render(&template, &current.feature, &current.group, &title, "");
        created = files::create(project.root(), &path, &text)?;
    } else if !path.is_file() {
        return Err(Error::usage(format!(
            "{}/{file} exists and is not a file",
            current.feature_directory
        )));
    }
    let mut status = status_of(project, &dir)?;
    status.created = Some(created);
    Ok(status)
}

fn status_of(project: &Project, dir: &Path) -> Result<FeatureReport> {
    let feature = dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let group = ident::group_for_dir(&feature).map_err(|error| Error::usage(error.to_string()))?;
    let feature_directory = relative(project, dir);
    Ok(FeatureReport {
        spec_file: format!("{feature_directory}/spec.md"),
        plan_file: format!("{feature_directory}/plan.md"),
        tasks_file: format!("{feature_directory}/tasks.md"),
        artifacts: ARTIFACTS
            .iter()
            .filter(|name| has_artifact(dir, name))
            .map(|name| name.to_string())
            .collect(),
        next_step: next_step(project, dir)?,
        created: None,
        feature,
        group,
        feature_directory,
    })
}

fn has_artifact(dir: &Path, name: &str) -> bool {
    let path = dir.join(name);
    if name.ends_with('/') {
        fs::read_dir(path).is_ok_and(|mut entries| entries.next().is_some())
    } else {
        path.is_file()
    }
}

// [impl:core/fr-022#1]
fn next_step(project: &Project, dir: &Path) -> Result<NextStep> {
    // The text of a document, or None if it is missing or not filled in yet.
    let finished = |file: &str, template: Template| -> Result<Option<String>> {
        let Some(text) = read_optional(&dir.join(file))? else {
            return Ok(None);
        };
        let template = templates::resolve(project, template)?;
        Ok((!templates::has_placeholders(&template, &text)).then_some(text))
    };
    let Some(spec) = finished("spec.md", templates::SPEC)? else {
        return Ok(NextStep::Specify);
    };
    if has_open_question(&spec) {
        return Ok(NextStep::Clarify);
    }
    if finished("plan.md", templates::PLAN)?.is_none() {
        return Ok(NextStep::Plan);
    }
    let Some(tasks) = finished("tasks.md", templates::TASKS)? else {
        return Ok(NextStep::Tasks);
    };
    let open = |line: &str| {
        let line = line.trim_start();
        line.starts_with("- [ ]") || line.starts_with("* [ ]")
    };
    Ok(if tasks.lines().any(open) {
        NextStep::Implement
    } else {
        NextStep::Converge
    })
}

/// Whether a clarification marker is left. One that is quoted as code or sits in
/// a comment is text about markers.
fn has_open_question(spec: &str) -> bool {
    static CODE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?s)```.*?```|`[^`\n]*`").expect("the pattern is a valid constant")
    });
    templates::without_comments(&CODE.replace_all(spec, "")).contains("[NEEDS CLARIFICATION")
}

#[derive(serde::Deserialize)]
struct FeatureJson {
    feature_directory: Option<String>,
}

// [impl:core/fr-030#1]
/// The active feature's directory, if one is set: `specs/<name>` in this
/// project, anything else is refused. It need not exist.
pub fn active(project: &Project) -> Result<Option<PathBuf>> {
    let from_env = match std::env::var(FEATURE_ENV) {
        Ok(value) => Some(value).filter(|value| !value.is_empty()),
        Err(VarError::NotPresent) => None,
        Err(VarError::NotUnicode(_)) => {
            return Err(Error::usage(format!("{FEATURE_ENV} is not valid UTF-8")));
        }
    };
    let value =
        match from_env {
            Some(value) => Some(value),
            None => {
                let path = project.feature_json();
                match read_optional(&path)? {
                    Some(text) => serde_json::from_str::<FeatureJson>(&text)
                        .map_err(|error| {
                            Error::usage(format!(
                                "{}: {error}; expected {{\"feature_directory\": \"specs/<name>\"}}",
                                path.display()
                            ))
                        })?
                        .feature_directory,
                    None => None,
                }
            }
        };
    value
        .filter(|value| !value.is_empty())
        .map(|value| feature_dir(project, &value))
        .transpose()
}

// [impl:core/fr-023#1]
/// Resolves a configured feature directory, absolute or relative to the
/// project root, to `specs/<name>`. Links are followed first, so none can lead
/// out of `specs/`.
fn feature_dir(project: &Project, value: &str) -> Result<PathBuf> {
    let specs = project.specs_dir();
    // `join` keeps an absolute path as it is
    let dir = project.root().join(value);
    let (real_dir, real_specs) = match (dir.canonicalize(), specs.canonicalize()) {
        (Ok(dir), Ok(specs)) => (dir, specs),
        _ => (normalize(&dir), normalize(&specs)),
    };
    match real_dir.file_name() {
        Some(name) if real_dir.parent() == Some(&real_specs) => Ok(specs.join(name)),
        _ => Err(Error::usage(format!(
            "the active feature {value} is not a directory in specs/ of this project; \
             correct .specify/feature.json or {FEATURE_ENV}"
        ))),
    }
}

/// Resolves `.` and `..` by name, for paths that do not exist.
fn normalize(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            _ => normalized.push(part),
        }
    }
    normalized
}

fn active_dir(project: &Project) -> Result<PathBuf> {
    let dir = active(project)?
        .ok_or_else(|| Error::usage("no active feature; run /specknit-specify first"))?;
    if !dir.is_dir() {
        return Err(Error::usage(format!(
            "the active feature {} does not exist; run /specknit-specify first",
            relative(project, &dir)
        )));
    }
    Ok(dir)
}

fn set_active(project: &Project, feature: &str) -> Result<()> {
    let json = serde_json::json!({ "feature_directory": format!("specs/{feature}") });
    files::replace(
        project.root(),
        &project.feature_json(),
        &format!("{json}\n"),
    )
    .map_err(|error| {
        Error::Io(format!(
            "specs/{feature} was created, but could not be made the active feature: {error}"
        ))
    })
}

fn next_number(specs: &Path) -> Result<u64> {
    let features = ident::feature_groups(specs).map_err(Error::io("read", specs))?;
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
fn requested_slug(specs: &Path, name: &str) -> Result<(String, String)> {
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
fn derived_slug(specs: &Path, description: &str) -> Result<(String, String)> {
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

fn group_for(slug: &str) -> Result<String> {
    ident::group_for_slug(slug).map_err(|error| Error::usage(error.to_string()))
}

fn owner(specs: &Path, group: &str) -> Result<Option<PathBuf>> {
    ident::group_owner(specs, group).map_err(Error::io("read", specs))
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

fn title_from_slug(slug: &str) -> String {
    let text = slug.replace('-', " ");
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_ascii_uppercase().to_string() + chars.as_str())
        .unwrap_or_default()
}

/// The feature name from the first heading of `spec.md`.
fn spec_title(dir: &Path) -> Option<String> {
    let text = fs::read_to_string(dir.join("spec.md")).ok()?;
    let heading = text.lines().find_map(|line| line.strip_prefix("# "))?;
    let title = heading.trim_start_matches("Feature Specification:").trim();
    (!title.is_empty()).then(|| title.to_string())
}

fn render(template: &str, feature: &str, group: &str, title: &str, description: &str) -> String {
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

fn relative(project: &Project, path: &Path) -> String {
    let parts: Vec<_> = match path.strip_prefix(project.root()) {
        Ok(inside) => inside
            .components()
            .filter(|part| matches!(part, Component::Normal(_)))
            .map(|part| part.as_os_str().to_string_lossy())
            .collect(),
        Err(_) => return path.to_string_lossy().replace('\\', "/"),
    };
    parts.join("/")
}

fn read_optional(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Error::io("read", path)(error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slug(description: &str) -> String {
        derived_slug(Path::new("does-not-exist"), description)
            .unwrap()
            .0
    }

    #[test]
    fn slugs_keep_the_first_meaningful_words() {
        assert_eq!(
            slug("Add a login with email and password"),
            "login-email-password"
        );
        assert_eq!(slug("2FA for admins"), "2fa-admins");
        assert_eq!(slug("to do"), "to-do");
        assert_eq!(slug("User's profile"), "users-profile");
    }

    #[test]
    fn russian_descriptions_give_ascii_slugs() {
        assert_eq!(slug("Добавить вход по паролю"), "vkhod-parolyu");
        assert_eq!(slug("Экспорт отчётов"), "eksport-otchetov");
    }

    #[test]
    fn a_description_without_usable_letters_is_refused() {
        assert!(derived_slug(Path::new("does-not-exist"), "登录 !!").is_err());
    }

    #[test]
    fn long_words_do_not_make_long_slugs() {
        assert!(slug(&"x".repeat(500)).len() <= MAX_SLUG_LEN);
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
