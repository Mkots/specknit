//! What specknit puts into a project.
//!
//! [`init`] installs the files that the binary carries: the document
//! [`templates`] and the agent [`skills`]. The manifest remembers them, so that
//! a later run can tell which ones the user edited.

pub mod init;
pub(crate) mod manifest;
pub mod skills;
pub mod templates;
