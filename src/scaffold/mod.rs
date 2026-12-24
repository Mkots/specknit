//! What specknit puts into a project.
//!
//! [`init`] installs the files that the binary carries: the document
//! [`templates`] and the agent [`skills`]. The manifest remembers them, so that
//! a later run can tell which ones the user edited. On request, a block in
//! `CLAUDE.md` tells every session of Claude Code about specknit.

mod claude_md;
pub mod init;
pub(crate) mod manifest;
mod preview;
pub mod skills;
pub mod templates;
