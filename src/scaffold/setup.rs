//! The modes of `specknit init`: how much of specknit a project uses.
//!
//! A mode chooses the skills, the policy in `specknit.toml` and the next steps.
//! It is recorded in the manifest, so that an update keeps it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use toml::Spanned;

use crate::adoption;
use crate::error::{Error, Result};
use crate::policy::Level;
use crate::project::CONFIG_FILE;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Setup {
    /// Traceability only.
    Minimal,
    /// With the tests and the gate.
    Standard,
    /// With edge cases and reviews.
    Strict,
    /// Code that was there before its requirements.
    Existing,
}

/// The first mode that a skill is for. Each one has those of the modes before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    Core,
    Checked,
    Everything,
}

/// What becomes of `specknit.toml`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// Set if the file has to change.
    pub content: Option<String>,
    pub warning: Option<String>,
}

impl Setup {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Minimal => "minimal",
            Self::Standard => "standard",
            Self::Strict => "strict",
            Self::Existing => "existing",
        }
    }

    pub fn has(self, tier: Tier) -> bool {
        tier <= match self {
            Self::Minimal => Tier::Core,
            Self::Standard | Self::Existing => Tier::Checked,
            Self::Strict => Tier::Everything,
        }
    }

    pub fn policy(self) -> Level {
        match self {
            Self::Minimal | Self::Existing => Level::Basic,
            Self::Standard => Level::Standard,
            Self::Strict => Level::Strict,
        }
    }

    // [impl:init-modes/fr-006#1]
    /// Names nothing that the mode leaves out.
    pub fn next_steps(self) -> &'static str {
        match self {
            Self::Minimal => {
                "run /specknit-specify <what you want to build> in Claude Code. When it is \
                 implemented, `specknit trace` shows whether each requirement has its code and tests"
            }
            Self::Standard => {
                "run /specknit-constitution, then /specknit-specify. When it is implemented and the \
                 tests ran, `specknit gate` gives the verdict"
            }
            Self::Strict => {
                "run /specknit-constitution, /specknit-specify, then /specknit-edges. The policy \
                 demands scenarios, edge cases and reviews, and `specknit gate` gives the verdict"
            }
            Self::Existing => {
                "`specknit adoption record` writes down which files have no requirement yet, and \
                 `specknit gate` demands one for new and changed files. Run /specknit-discover \
                 --path <directory> for the part that you change next, then /specknit-specify"
            }
        }
    }

    /// The settings with everything that the mode needs.
    pub fn settings(self, text: Option<&str>, previous: Option<Self>) -> Result<Settings> {
        let mut settings = self.with_policy(text, previous)?;
        // [impl:adoption/fr-008#1]
        let now = settings.content.as_deref().or(text).unwrap_or_default();
        if self == Self::Existing && !read(now)?.contains_key("adoption") {
            let newline = newline(now);
            let mode = adoption::Mode::default().as_str();
            settings.content = Some(format!("adoption.mode = \"{mode}\"{newline}{now}"));
        }
        Ok(settings)
    }

    // [impl:init-modes/fr-004#1]
    /// Bring the policy of the mode into the settings. One that differs from the
    /// `previous` mode belongs to the user.
    fn with_policy(self, text: Option<&str>, previous: Option<Self>) -> Result<Settings> {
        let wanted = self.policy().as_str();
        let line = format!("policy = \"{wanted}\"");
        let Some(text) = text else {
            return Ok(Settings {
                content: Some(format!(
                    "# Settings of specknit. The policy says what `specknit gate` demands.\n{line}\n"
                )),
                warning: None,
            });
        };
        let newline = newline(text);
        let content = match read(text)?.get("policy") {
            None => format!("{line}{newline}{newline}{text}"),
            Some(found) if level(found.get_ref()) == Some(wanted) => return Ok(Settings::default()),
            Some(found) => {
                let old = previous.map(|previous| previous.policy().as_str());
                if old.is_none() || found.get_ref().as_str() != old {
                    let warning = format!(
                        "{CONFIG_FILE} has a policy of its own, and init does not change it; the \
                         mode {} goes with the level \"{wanted}\"",
                        self.as_str()
                    );
                    return Ok(Settings {
                        content: None,
                        warning: Some(warning),
                    });
                }
                let span = found.span();
                format!("{}\"{wanted}\"{}", &text[..span.start], &text[span.end..])
            }
        };
        Ok(Settings {
            content: Some(content),
            warning: None,
        })
    }
}

/// The keys at the top of the file.
fn read(text: &str) -> Result<BTreeMap<String, Spanned<toml::Value>>> {
    toml::from_str(text).map_err(|error| Error::usage(format!("{CONFIG_FILE}: {error}")))
}

fn newline(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

/// The policy is a name or a table.
fn level(policy: &toml::Value) -> Option<&str> {
    policy.as_str().or_else(|| policy.get("level")?.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_policy_of_the_previous_mode_is_replaced() {
        let settings = |text, previous| Setup::Strict.settings(Some(text), previous).unwrap();
        for (text, previous, expected) in [
            ("", None, Some("policy = \"strict\"\n\n")),
            (
                "[lint]\r\n",
                None,
                Some("policy = \"strict\"\r\n\r\n[lint]\r\n"),
            ),
            (
                "# mine\npolicy = 'basic' # why\n",
                Some(Setup::Minimal),
                Some("# mine\npolicy = \"strict\" # why\n"),
            ),
            ("policy = \"strict\"\n", None, None),
            ("[policy]\nlevel = \"strict\"\n", None, None),
        ] {
            let found = settings(text, previous);
            assert_eq!(found.content.as_deref(), expected, "{text}");
            assert_eq!(found.warning, None, "{text}");
        }
        for (text, previous) in [
            ("policy = \"basic\"\n", None),
            ("policy = \"standard\"\n", Some(Setup::Minimal)),
            ("policy.level = \"basic\"\n", Some(Setup::Minimal)),
            ("[policy]\nrequire_edges = true\n", Some(Setup::Minimal)),
        ] {
            let found = settings(text, previous);
            assert_eq!(found.content, None, "{text}");
            assert!(found.warning.unwrap().contains("\"strict\""), "{text}");
        }
        assert!(Setup::Strict.settings(Some("policy ="), None).is_err());
    }

    #[test]
    fn an_existing_project_looks_at_its_record() {
        let settings = |text| Setup::Existing.settings(Some(text), None).unwrap().content;
        assert_eq!(
            settings("[lint]\n").unwrap(),
            "adoption.mode = \"new-and-changed\"\npolicy = \"basic\"\n\n[lint]\n"
        );
        assert_eq!(
            settings("policy = \"basic\"\n[adoption]\nmode = \"new\"\n"),
            None
        );
    }
}
