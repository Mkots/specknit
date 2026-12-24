//! `specknit init`: scaffolds `.specify/` and the agent skills.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::claude_md::{self, CLAUDE_MD};
use super::manifest::Decision;
pub use super::manifest::{MANIFEST, Manifest, hash};
pub use super::preview::FileDiff;
use super::{skills, templates};
use crate::error::{Error, Result};
use crate::files::{self, read_optional};
use crate::output::{Report, to_json};

/// Holds the project's own text, so it is created once and never overwritten.
pub const CONSTITUTION: &str = ".specify/memory/constitution.md";

// [impl:core/fr-015#1]
/// Keeps the lock of `feature new` out of the project's history.
const LOCAL_IGNORES: (&str, &str) = (".specify/.gitignore", "/feature.lock\n");

#[derive(Debug, Clone)]
pub struct Options {
    pub agent: String,
    /// Overwrite files the user edited.
    pub force: bool,
    /// Also maintain the block in `CLAUDE.md`.
    pub claude_md: bool,
    pub mode: Mode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Write,
    /// Change nothing and tell what would change.
    Preview {
        /// With the differences in each file.
        diff: bool,
    },
}

/// Paths are relative to the root, with `/` separators. In a preview, the lists
/// say what would happen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InitReport {
    pub root: PathBuf,
    pub agent: String,
    pub preview: bool,
    pub created: Vec<String>,
    pub updated: Vec<String>,
    /// Edited by the user and replaced because of `--force`.
    pub overwritten: Vec<String>,
    pub unchanged: Vec<String>,
    /// Edited by the user and therefore left alone.
    pub kept: Vec<String>,
    pub warnings: Vec<String>,
    /// Set if they were asked for.
    pub diffs: Vec<FileDiff>,
}

impl InitReport {
    fn preview_text(&self) -> String {
        let mut lines = vec![format!(
            "Preview for {}: nothing was written",
            self.root.display()
        )];
        for (title, paths) in [
            ("Would create", &self.created),
            ("Would update", &self.updated),
            (
                "Would overwrite although they were edited, because of --force",
                &self.overwritten,
            ),
            (
                "Would keep because they were edited (--force overwrites them)",
                &self.kept,
            ),
            ("Unchanged", &self.unchanged),
        ] {
            if !paths.is_empty() {
                lines.push(format!("{title}:"));
                lines.extend(paths.iter().map(|path| format!("  {path}")));
            }
        }
        lines.extend(self.warnings.iter().map(|w| format!("Warning: {w}")));
        for file in &self.diffs {
            lines.extend([String::new(), file.diff.clone()]);
        }
        lines.join("\n")
    }
}

impl Report for InitReport {
    fn text(&self) -> String {
        if self.preview {
            return self.preview_text();
        }
        let written = self.created.len() + self.updated.len() + self.overwritten.len();
        let mut lines = vec![format!(
            "Initialized {}: {written} files written, {} unchanged",
            self.root.display(),
            self.unchanged.len()
        )];
        if !self.kept.is_empty() {
            lines.push("Kept because they were edited (--force overwrites them):".to_string());
            lines.extend(self.kept.iter().map(|path| format!("  {path}")));
        }
        lines.extend(self.warnings.iter().map(|w| format!("Warning: {w}")));
        lines.push("Next: run /specknit-constitution, then /specknit-specify".to_string());
        lines.join("\n")
    }
}

/// What to do, decided before the first change.
struct Plan {
    report: InitReport,
    /// Files to replace, in this order.
    pending: Vec<(PathBuf, Vec<u8>)>,
    /// Set if it is missing.
    constitution: Option<PathBuf>,
}

// [impl:core/fr-012#1]
/// Install [`templates::all`] and the agent's [`skills::Agent::files`] into
/// `root`, creating it if missing.
pub fn init(root: &Path, options: &Options) -> Result<InitReport> {
    let plan = plan(root, options)?;
    // [impl:upgrade-preview/fr-003#1]
    let exists = root.try_exists().map_err(Error::io("read", root))?;
    if options.mode == Mode::Write {
        fs::create_dir_all(root).map_err(Error::io("create", root))?;
    } else if !exists {
        return Ok(plan.report);
    }
    // Refuse a bad destination before the first change.
    let targets = plan.pending.iter().map(|(target, _)| target);
    for target in targets.chain(&plan.constitution) {
        files::target(root, target)?;
    }
    if options.mode != Mode::Write {
        return Ok(plan.report);
    }

    // [impl:core/fr-014#1]
    if let Some(constitution) = &plan.constitution {
        files::create(root, constitution, templates::CONSTITUTION.content)?;
    }
    // The manifest comes last. After an interruption the next run finds the
    // files that are already new, or keeps them as edited.
    for (target, content) in plan.pending {
        files::replace(root, &target, &content)?;
    }
    Ok(plan.report)
}

// [impl:upgrade-preview/fr-001#1]
/// Read what is there and decide about each file. Writes nothing.
fn plan(root: &Path, options: &Options) -> Result<Plan> {
    let agent = skills::agent(&options.agent)?;
    // --force also repairs an unreadable manifest.
    let mut manifest = match Manifest::load(root) {
        Err(_) if options.force => Manifest::default(),
        Err(error) => {
            return Err(Error::usage(format!(
                "{error}; restore the file, or run `specknit init --force`, which also resets edited \
                 templates and skills"
            )));
        }
        Ok(manifest) => manifest.unwrap_or_default(),
    };
    let templates = templates::all()
        .iter()
        .map(|file| (format!(".specify/templates/{}", file.name), file.content));
    // [impl:upgrade-preview/fr-004#1]
    let skills = agent
        .files()
        .iter()
        .map(|file| (file.path.to_string(), file.content));

    let mut plan = Plan {
        report: InitReport {
            root: std::path::absolute(root).map_err(Error::io("resolve", root))?,
            agent: options.agent.clone(),
            preview: options.mode != Mode::Write,
            created: Vec::new(),
            updated: Vec::new(),
            overwritten: Vec::new(),
            unchanged: Vec::new(),
            kept: Vec::new(),
            warnings: Vec::new(),
            diffs: Vec::new(),
        },
        pending: Vec::new(),
        constitution: None,
    };
    let show_diff = options.mode == Mode::Preview { diff: true };
    let ignores = std::iter::once((LOCAL_IGNORES.0.to_string(), LOCAL_IGNORES.1));
    for (path, content) in ignores.chain(templates).chain(skills) {
        let shipped = hash(content.as_bytes());
        let installed = read_optional(&root.join(&path))?;
        let found = installed.as_deref().map(hash);
        let decision = manifest.decide(&path, &shipped, found.as_deref(), options.force);
        let is_edited = found.is_some() && manifest.files.get(&path) != found.as_ref();
        plan.add(
            root,
            &path,
            installed.as_deref(),
            content.as_bytes(),
            (decision, is_edited),
            show_diff,
        );
        if decision != Decision::Keep {
            manifest.files.insert(path, shipped);
        }
    }

    // [impl:claude-md/fr-001#1]
    if options.claude_md {
        plan.integrate(root, &mut manifest, options.force, show_diff)?;
    }

    let constitution = root.join(CONSTITUTION);
    let has_constitution = constitution
        .try_exists()
        .map_err(Error::io("read", &constitution))?;
    if has_constitution {
        plan.report.unchanged.push(CONSTITUTION.to_string());
    } else {
        plan.report.created.push(CONSTITUTION.to_string());
        plan.constitution = Some(constitution);
    }

    manifest.version = env!("CARGO_PKG_VERSION").to_string();
    manifest.agent = options.agent.clone();
    let json = format!("{}\n", to_json(&manifest)?);
    let installed = read_optional(&root.join(MANIFEST))?;
    let decision = if installed.as_deref().map(hash) == Some(hash(json.as_bytes())) {
        Decision::Unchanged
    } else {
        Decision::Write
    };
    // its differences would only be hashes
    let (installed, json) = (installed.as_deref(), json.as_bytes());
    plan.add(root, MANIFEST, installed, json, (decision, false), false);
    Ok(plan)
}

impl Plan {
    /// Note what happens to a file. The decision comes with whether the user
    /// edited the file.
    fn add(
        &mut self,
        root: &Path,
        path: &str,
        installed: Option<&[u8]>,
        content: &[u8],
        (decision, is_edited): (Decision, bool),
        show_diff: bool,
    ) {
        let report = &mut self.report;
        let list = match decision {
            Decision::Unchanged => &mut report.unchanged,
            Decision::Keep => &mut report.kept,
            Decision::Write if installed.is_none() => &mut report.created,
            Decision::Write if is_edited => &mut report.overwritten,
            Decision::Write => &mut report.updated,
        };
        list.push(path.to_string());
        if decision == Decision::Write {
            self.pending.push((root.join(path), content.to_vec()));
        }
        if let Some(installed) = installed
            && show_diff
            && decision != Decision::Unchanged
        {
            let diff = FileDiff::new(path, installed, content);
            report.diffs.push(diff);
        }
    }

    fn integrate(
        &mut self,
        root: &Path,
        manifest: &mut Manifest,
        force: bool,
        show_diff: bool,
    ) -> Result<()> {
        let installed = read_optional(&root.join(CLAUDE_MD))?;
        let integration = claude_md::integrate(installed.as_deref(), manifest, force);
        self.report.warnings.extend(integration.warning);
        let Some(content) = integration.content else {
            self.report.unchanged.push(CLAUDE_MD.to_string());
            return Ok(());
        };
        let decision = (integration.decision, integration.is_edited);
        let installed = installed.as_deref();
        self.add(root, CLAUDE_MD, installed, &content, decision, show_diff);
        if integration.decision != Decision::Keep {
            manifest.claude_md = Some(integration.hash);
        }
        // [impl:claude-md/fr-005#1]
        if installed.is_none() && root.join("AGENTS.md").is_file() {
            self.report.warnings.push(format!(
                "Claude Code may read only {CLAUDE_MD} from now on, and not AGENTS.md; add a line \
                 `@AGENTS.md` to {CLAUDE_MD} to import it"
            ));
        }
        Ok(())
    }
}
