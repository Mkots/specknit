//! Shared error type and exit-code convention.
//!
//! Exit codes match flashtrace: `0` clean, `1` the command ran and found
//! defects, `2` it could not run (usage, missing prerequisites, I/O). An
//! [`Error`] always means `2`; findings are not errors, see [`Outcome`].

use std::fmt;
use std::path::Path;
use std::process::ExitCode;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    /// The request cannot be carried out as given: bad value, missing
    /// prerequisite, conflicting state. The message says what to do about it.
    Usage(String),
    /// A file operation failed; the message names the path.
    Io(String),
    /// The command is part of the CLI but has no implementation yet.
    NotImplemented(&'static str),
}

impl Error {
    pub fn usage(message: impl Into<String>) -> Self {
        Error::Usage(message.into())
    }

    /// For `map_err`: `Error::io("read", path)`.
    pub fn io(action: &str, path: &Path) -> impl FnOnce(std::io::Error) -> Self + use<> {
        let context = format!("cannot {action} {}", path.display());
        move |error| Error::Io(format!("{context}: {error}"))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Usage(message) | Error::Io(message) => f.write_str(message),
            Error::NotImplemented(command) => write!(f, "{command} is not implemented yet"),
        }
    }
}

impl std::error::Error for Error {}

/// What a command that ran to the end found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Clean,
    Defects,
}

impl Outcome {
    /// The outcome of a report whose verdict is `ok`.
    pub fn of(ok: bool) -> Self {
        if ok { Self::Clean } else { Self::Defects }
    }
}

// [impl:core/fr-027#1]
impl From<Outcome> for ExitCode {
    fn from(outcome: Outcome) -> Self {
        match outcome {
            Outcome::Clean => ExitCode::from(0),
            Outcome::Defects => ExitCode::from(1),
        }
    }
}
