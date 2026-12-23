//! The changes tray (2.8's `ChangesTray`): the thread's open proposals, each against the file as it is
//! now, counted ("3 files, +12 −4") and ordered for the review: new files, changed files, files to delete,
//! a file the agent moved shown as one.

use std::cell::RefCell;

use super::hunks;
use crate::memo::{Memo, memo};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChangeKind {
    Created,
    Modified,
    Deleted,
}

/// One file's open proposal, ready to review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayChange {
    pub path: String,
    pub kind: ChangeKind,
    /// The file as the agent read it ("" for a new one).
    pub original: String,
    pub proposed: String,
    /// The file as it is now (`None`: not there).
    pub current: Option<String>,
}

impl TrayChange {
    /// The review of this change against the file as it is.
    pub fn review(&self) -> hunks::Review {
        hunks::review(
            &self.original,
            self.current.as_deref().unwrap_or(""),
            &self.proposed,
        )
    }

    /// The counts and the overlap the tray shows, kept between redraws: each is a diff of the whole file.
    fn figures(&self) -> ((usize, usize), bool) {
        thread_local!(static KEPT: Memo<((usize, usize), bool)> = RefCell::default());
        memo(
            &KEPT,
            (&self.original, &self.current, &self.proposed),
            || {
                let hunks = self.review().hunks;
                (hunks::count(&hunks), hunks.iter().any(|h| h.base.is_some()))
            },
        )
    }

    /// Lines added and removed, against the file as it is.
    pub fn counts(&self) -> (usize, usize) {
        self.figures().0
    }

    /// The user changed lines the agent changed too.
    pub fn overlaps(&self) -> bool {
        self.figures().1
    }
}

pub fn kind_of(original: Option<&str>, deleted: bool) -> ChangeKind {
    match (deleted, original) {
        (true, _) => ChangeKind::Deleted,
        (false, None | Some("")) => ChangeKind::Created,
        _ => ChangeKind::Modified,
    }
}

/// The tray's words: "1 file, +3 −1", "3 files, +12 −4".
pub fn label(changes: &[TrayChange], locale: spectrum_ui::i18n::Locale) -> (String, usize, usize) {
    use spectrum_ui::i18n::Message as _;
    use spectrum_ui::i18n::agents::Key as T;
    let (added, removed) = changes
        .iter()
        .map(TrayChange::counts)
        .fold((0, 0), |(a, r), (x, y)| (a + x, r + y));
    let n = changes.len();
    (
        if n == 1 {
            T::TrayOneFile.text(locale).to_owned()
        } else {
            T::TrayFiles.fill(locale, &[("n", &n)])
        },
        added,
        removed,
    )
}

/// A new file whose text is a deleted file's: the pair is a file moved or renamed (new path, old path).
pub fn renames(changes: &[TrayChange]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for c in changes.iter().filter(|c| c.kind == ChangeKind::Created) {
        if let Some(gone) = changes.iter().find(|g| {
            g.kind == ChangeKind::Deleted
                && !g.original.is_empty()
                && g.original == c.proposed
                && !out.iter().any(|(_, old)| *old == g.path)
        }) {
            out.push((c.path.clone(), gone.path.clone()));
        }
    }
    out
}

/// The review's order: by kind (new, changed, deleted), then by path.
pub fn ordered(mut changes: Vec<TrayChange>) -> Vec<TrayChange> {
    changes.sort_by(|a, b| (a.kind, &a.path).cmp(&(b.kind, &b.path)));
    changes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(path: &str, kind: ChangeKind, original: &str, proposed: &str) -> TrayChange {
        TrayChange {
            path: path.into(),
            kind,
            original: original.into(),
            proposed: proposed.into(),
            current: (kind != ChangeKind::Created).then(|| original.into()),
        }
    }

    #[test]
    fn the_tray_counts_against_the_file_now() {
        let changes = vec![
            change(
                "a.tex",
                ChangeKind::Modified,
                "1\n2\n3\n",
                "1\nB\n3\nadded\n",
            ),
            change("new.tex", ChangeKind::Created, "", "x\ny\n"),
            change("old.tex", ChangeKind::Deleted, "x\ny\n", ""),
        ];
        assert_eq!(
            label(&changes, spectrum_ui::i18n::Locale::EnAu),
            ("3 files,".into(), 4, 3)
        );
        assert_eq!(renames(&changes), [("new.tex".into(), "old.tex".into())]);
        let order: Vec<_> = ordered(changes).into_iter().map(|c| c.path).collect();
        assert_eq!(order, ["new.tex", "a.tex", "old.tex"]);
        assert_eq!(kind_of(Some(""), false), ChangeKind::Created);
        assert_eq!(kind_of(Some("x"), true), ChangeKind::Deleted);
    }

    #[test]
    fn an_edit_of_the_users_since_shows_as_an_overlap() {
        let mut c = change("a.tex", ChangeKind::Modified, "1\n2\n3\n", "1\nB\n3\n");
        assert!(!c.overlaps());
        c.current = Some("1\nmine\n3\n".into());
        assert!(c.overlaps());
        // an edit elsewhere is no overlap, and the count follows the file as it is
        c.current = Some("0\n1\n2\n3\n".into());
        assert!(!c.overlaps());
        assert_eq!(c.counts(), (1, 1));
    }
}
