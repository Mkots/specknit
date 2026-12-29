//! What specknit puts into a project.
//!
//! [`init`] installs the files that the binary carries: the document
//! [`templates`] and the agent [`skills`]. The manifest remembers them, so that
//! a later run can tell which ones the user edited, and which mode (`setup`)
//! chose the skills and the policy. On request, a block in
//! `CLAUDE.md` tells every session of Claude Code about specknit, and an entry in
//! its settings calls `specknit hook`.

mod claude_md;
mod hooks;
pub mod init;
pub(crate) mod manifest;
mod preview;
mod setup;
pub mod skills;
pub mod templates;
