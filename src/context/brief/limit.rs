//! Cutting a brief to a size. What is most important stays longest.

use super::{Brief, Omitted};
use crate::error::{Error, Result};
use crate::output::{Report, to_json};

/// The part of the limit that a constitution may take if not everything fits.
const CONSTITUTION_SHARE: usize = 3;

impl Brief {
    // [impl:brief/fr-005#1]
    /// The brief with as much as fits into `max` bytes, printed as JSON or as
    /// text, with the newline at the end.
    pub fn within(mut self, max: usize, json: bool) -> Result<Self> {
        self.limits.max_bytes = Some(max);
        let size = |brief: &Self| -> Result<usize> {
            let text = if json { to_json(brief)? } else { brief.text() };
            Ok(text.len() + 1)
        };
        if size(&self)? <= max {
            return Ok(self);
        }
        let total = self.entries();
        for room in [max / CONSTITUTION_SHARE, 0] {
            self.shorten_constitution(room);
            if size(&self.first(0))? > max {
                continue;
            }
            // The most entries that are known to fit, and the fewest that may
            // not.
            let (mut fits, mut over) = (0, total + 1);
            while over - fits > 1 {
                let middle = fits.midpoint(over);
                if size(&self.first(middle))? <= max {
                    fits = middle;
                } else {
                    over = middle;
                }
            }
            return Ok(self.first(fits));
        }
        let needed = size(&self.first(0))?;
        Err(Error::usage(format!(
            "the brief does not fit into {max} bytes; without any requirement it has {needed}"
        )))
    }

    /// Keep whole lines from the beginning, at most `room` bytes.
    fn shorten_constitution(&mut self, room: usize) {
        let constitution = &mut self.constitution;
        if constitution.text.len() <= room {
            return;
        }
        let end = constitution.text[..constitution.text.floor_char_boundary(room + 1)]
            .rfind('\n')
            .unwrap_or(0);
        constitution.text.truncate(end);
        constitution.lines = constitution.text.lines().count();
    }

    fn entries(&self) -> usize {
        self.focus.len()
            + self.requirements.len()
            + self.affected.len()
            + self.gaps.len()
            + self.decisions.len()
            + self.stack.len()
            + self.untraced_files.len()
            + self.unusable_results.len()
            + self.tests.len()
            + self.dependencies.len()
            + self.code.len()
            + self.bindings.len()
            + self.links.len()
            + self.changed_files.len()
    }

    /// The `count` most important entries, and how many are left out.
    fn first(&self, count: usize) -> Self {
        let mut brief = self.clone();
        let mut left = count;
        let mut omitted = Vec::new();
        macro_rules! keep {
            ($list:ident) => {
                let total = brief.$list.len();
                let kept = total.min(left);
                left -= kept;
                brief.$list.truncate(kept);
                if kept < total {
                    omitted.push(Omitted {
                        list: stringify!($list),
                        count: total - kept,
                        total,
                    });
                }
            };
        }
        keep!(focus);
        // The texts of the focus come before the other lists, and the others
        // after them.
        let own_texts = self.own_texts.min(left);
        left -= own_texts;
        keep!(affected);
        keep!(gaps);
        keep!(decisions);
        keep!(stack);
        keep!(untraced_files);
        keep!(unusable_results);
        keep!(tests);
        keep!(dependencies);
        left += own_texts;
        keep!(requirements);
        keep!(code);
        keep!(bindings);
        keep!(links);
        keep!(changed_files);
        let _ = left;
        brief.omitted = omitted;
        brief
    }
}
