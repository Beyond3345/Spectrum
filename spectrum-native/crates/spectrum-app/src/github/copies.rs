//! Conflicted copies (2.8's `SyncBanners.tsx`): the files a GitHub pull or a sync app put beside a file
//! that changed in two places at once. The Files list marks them, and a banner over the editor offers
//! Compare, Use this copy and Delete copy, a copy at a time. Nothing here loses text: Use this copy saves a
//! checkpoint first, and Delete copy goes to the Bin.

use std::collections::BTreeMap;
use std::path::Path;

use spectrum_core::UserNotice;
use spectrum_git::{HunkKind, diff_text, history, is_text};

/// The conflicted copies among the project's files ('/'-separated), each with its original's path.
/// `machine_names`: the system's names for the user's computers, which OneDrive puts in its copies' names.
pub fn conflict_copies_in(files: &[String], machine_names: &[String]) -> BTreeMap<String, String> {
    spectrum_core::project::conflict_copies(files, machine_names)
        .into_iter()
        .collect()
}

/// What the banner shows: the first copy by name, its original, and how many more wait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyBanner {
    pub copy: String,
    pub original: String,
    pub more: usize,
    /// Whether the two can be shown side by side (text files).
    pub comparable: bool,
}

impl CopyBanner {
    pub fn first(conflicts: &BTreeMap<String, String>) -> Option<Self> {
        let (copy, original) = conflicts.iter().next()?;
        Some(Self {
            copy: copy.clone(),
            original: original.clone(),
            more: conflicts.len() - 1,
            comparable: is_text(copy),
        })
    }

    pub fn line(&self, locale: spectrum_i18n::Locale) -> String {
        use spectrum_i18n::Message as _;
        use spectrum_i18n::research::Key;
        match self.more {
            0 => Key::GitConflictCopyOf.fill(locale, &[("file", &self.original)]),
            n => {
                Key::GitConflictCopyOfMore.fill(locale, &[("file", &self.original), ("count", &n)])
            }
        }
    }
}

pub(crate) fn name_of(rel: &str) -> &str {
    rel.rsplit('/').next().unwrap_or(rel)
}

/// Use this copy: after a checkpoint ("Before using …"), the copy takes its original's place and is gone.
/// Blocking. `failed`: the notice's title when the copy can't take its place.
pub fn use_copy(root: &Path, copy: &str, original: &str, failed: &str) -> Result<(), UserNotice> {
    let label: String = format!("Before using {}", name_of(copy))
        .chars()
        .take(120)
        .collect();
    history::create(root, &label, history::Reason::Manual).map_err(|e| e.notice())?;
    let (from, to) = (root.join(copy), root.join(original));
    std::fs::rename(&from, &to).map_err(|e| UserNotice::new(failed, e.to_string()))
}

/// One line of the comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompareLine {
    Same(String),
    /// In the original only.
    Removed(String),
    /// In the copy only.
    Added(String),
    /// Unchanged lines left out.
    Gap(usize),
}

/// The original against its copy, as lines: what only one has, with three unchanged lines around each
/// change.
pub fn compare(original: &str, copy: &str) -> Vec<CompareLine> {
    const AROUND: usize = 3;
    let (old, new): (Vec<&str>, Vec<&str>) = (original.lines().collect(), copy.lines().collect());
    let changes = diff_text(original, copy);
    let mut out = Vec::new();
    let mut at = 0; // the next old line not yet shown
    let same = |out: &mut Vec<CompareLine>, from: usize, to: usize| {
        out.extend(
            old[from.min(old.len())..to.min(old.len())]
                .iter()
                .map(|l| CompareLine::Same((*l).to_owned())),
        );
    };
    for hunk in &changes.hunks {
        let before = hunk.old_lines.start;
        if before > at {
            let from = before.saturating_sub(AROUND).max(at);
            // the lines after the last change, then a gap, then the lines before this one
            let after = (at + AROUND).min(from);
            if at > 0 {
                same(&mut out, at, after);
            }
            let skipped = from - if at > 0 { after } else { at };
            if skipped > 0 {
                out.push(CompareLine::Gap(skipped));
            }
            same(&mut out, from, before);
        }
        if hunk.kind != HunkKind::Added {
            out.extend(
                old[hunk.old_lines.start.min(old.len())..hunk.old_lines.end.min(old.len())]
                    .iter()
                    .map(|l| CompareLine::Removed((*l).to_owned())),
            );
        }
        if hunk.kind != HunkKind::Removed {
            out.extend(
                new[hunk.new_lines.start.min(new.len())..hunk.new_lines.end.min(new.len())]
                    .iter()
                    .map(|l| CompareLine::Added((*l).to_owned())),
            );
        }
        at = hunk.old_lines.end;
    }
    if !changes.hunks.is_empty() && at < old.len() {
        let after = (at + AROUND).min(old.len());
        same(&mut out, at, after);
        if old.len() > after {
            out.push(CompareLine::Gap(old.len() - after));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_are_found_and_offered_one_at_a_time() {
        let files: Vec<String> = [
            "main.tex",
            "main (GitHub’s conflicted copy 2026-10-18 104233).tex",
            "figures/plot.png",
            "figures/plot (GitHub’s conflicted copy 2026-10-18 104233).png",
            "notes (draft).md",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
        let found = conflict_copies_in(&files, &[]);
        assert_eq!(found.len(), 2);
        let banner = CopyBanner::first(&found).unwrap();
        assert_eq!(banner.original, "figures/plot.png");
        assert!(!banner.comparable, "a picture has no side by side");
        assert_eq!(
            banner.line(spectrum_i18n::Locale::EnAu),
            "Conflict copy of figures/plot.png (and 1 more)"
        );
        assert_eq!(
            found["main (GitHub’s conflicted copy 2026-10-18 104233).tex"],
            "main.tex"
        );
    }

    #[test]
    fn using_a_copy_keeps_the_original_in_a_checkpoint() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join(".spectrum")).unwrap();
        std::fs::write(
            root.join(".spectrum/project.json"),
            r#"{"id":"p1","name":"Paper"}"#,
        )
        .unwrap();
        let copy = "main (GitHub’s conflicted copy 2026-10-18 104233).tex";
        std::fs::write(root.join("main.tex"), "mine\n").unwrap();
        std::fs::write(root.join(copy), "GitHub's\n").unwrap();
        use_copy(root, copy, "main.tex", "Couldn’t use the copy").unwrap();
        assert_eq!(
            std::fs::read_to_string(root.join("main.tex")).unwrap(),
            "GitHub's\n"
        );
        assert!(!root.join(copy).exists());
        let list = history::list(root).unwrap();
        assert!(list[0].label.starts_with("Before using main (GitHub"));
        assert_eq!(
            history::read_file(root, list[0].id, "main.tex").unwrap(),
            b"mine\n"
        );
    }

    #[test]
    fn a_comparison_shows_each_change_with_a_few_lines_around_it() {
        let lines = |change: Option<(usize, &str)>| {
            (0..20)
                .map(|i| match change {
                    Some((at, text)) if at == i => text.to_owned(),
                    _ => format!("line {i}"),
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        let shown = compare(&lines(None), &lines(Some((10, "changed"))));
        assert_eq!(
            shown,
            [
                CompareLine::Gap(7),
                CompareLine::Same("line 7".into()),
                CompareLine::Same("line 8".into()),
                CompareLine::Same("line 9".into()),
                CompareLine::Removed("line 10".into()),
                CompareLine::Added("changed".into()),
                CompareLine::Same("line 11".into()),
                CompareLine::Same("line 12".into()),
                CompareLine::Same("line 13".into()),
                CompareLine::Gap(6),
            ]
        );
        assert_eq!(compare("same\n", "same\n"), []);
    }
}
