//! Shared error type and exit-code convention.
//!
//! Exit codes match flashtrace: `0` clean, `1` the command ran and found
//! defects, `2` it could not run (usage, missing prerequisites, I/O). An
//! [`Error`] always means `2`, and so does a report about something that could
//! not be evaluated; findings are not errors, see [`Outcome`].

use std::fmt;
use std::io;
use std::path::Path;
use std::process::ExitCode;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    /// The request cannot be carried out as given: bad value, missing
    /// prerequisite, conflicting state. The message says what to do about it.
    Usage(String),
    /// A file operation failed. `context` says which one and names the path,
    /// and `source` has the cause.
    Io { context: String, source: io::Error },
    /// A value cannot be converted to JSON.
    Json(serde_json::Error),
    /// The command is part of the CLI but has no implementation yet.
    NotImplemented(&'static str),
}

impl Error {
    pub fn usage(message: impl Into<String>) -> Self {
        Error::Usage(message.into())
    }

    /// For `map_err`: `Error::io("read", path)`.
    pub fn io(action: &str, path: &Path) -> impl FnOnce(io::Error) -> Self {
        move |source| Error::Io {
            context: format!("cannot {action} {}", path.display()),
            source,
        }
    }

    /// Put `prefix` in front of the message and keep the cause.
    pub fn within(self, prefix: impl fmt::Display) -> Self {
        match self {
            Error::Io { context, source } => Error::Io {
                context: format!("{prefix}: {context}"),
                source,
            },
            error => Error::Usage(format!("{prefix}: {error}")),
        }
    }
}

/// The whole message, including the cause that `source` returns as well.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Usage(message) => f.write_str(message),
            Error::Io { context, source } => write!(f, "{context}: {source}"),
            Error::Json(error) => write!(f, "cannot convert to JSON: {error}"),
            Error::NotImplemented(command) => write!(f, "{command} is not implemented yet"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io { source, .. } => Some(source),
            Error::Json(error) => Some(error),
            Error::Usage(_) | Error::NotImplemented(_) => None,
        }
    }
}

/// What a command that ran to the end found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Clean,
    Defects,
    /// Something could not be evaluated, and the report says what.
    Incomplete,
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
            Outcome::Incomplete => ExitCode::from(2),
        }
    }
}
