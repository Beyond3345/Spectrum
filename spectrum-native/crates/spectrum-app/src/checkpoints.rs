//! Tools › Versions: the project's checkpoints (2.8's `VersionsTab.tsx`). Save one with a label, and per
//! checkpoint Compare with current, What changed, Restore this checkpoint…, Rename… and Delete…; the
//! comparison sheet restores one file; Delete automatic checkpoints older than… at the foot. The panel
//! reads and edits the history itself (`spectrum_git::history`, off the UI thread); saving and restoring
//! touch the open files, so it asks and the workspace runs them (`CheckpointsEvent`).

mod sheet;
mod view;

use std::path::PathBuf;

use gpui_kit::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, ListAlignment,
    ListState, Subscription, Task, Window, px,
};
use spectrum_core::UserNotice;
use spectrum_git::history::{self, ChangeStatus, Checkpoint, FileChange, Reason};
use spectrum_i18n::research::Key as K;
use spectrum_i18n::{Locale, Message};
use spectrum_ui::input::{InputEvent, InputState};
use spectrum_ui::{Tone, ask, confirm, show_notice, tr, tr_fill};

use crate::github::{CompareLine, compare};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckpointsEvent {
    /// Save checkpoint, with the label typed (maybe empty).
    Save(String),
    /// The user said yes to restoring checkpoint `id`: the whole project, or one file.
    Restore {
        id: u64,
        number: u64,
        file: Option<String>,
    },
}

/// What the comparison sheet shows: a checkpoint against the files now, or what it changed from the one before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareKind {
    Current,
    Changes,
}

/// The selected file's side of the sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileView {
    Loading,
    Lines(Vec<CompareLine>),
    /// Binary on either side (V8).
    Binary,
    /// Checkpoints don't keep it now (too big, unreadable).
    Untracked,
    Failed(String),
}

pub struct Diff {
    pub kind: CompareKind,
    pub checkpoint: Checkpoint,
    pub previous: Option<Checkpoint>,
    /// `None` while reading.
    pub files: Option<Result<Vec<FileChange>, String>>,
    pub selected: Option<String>,
    pub view: FileView,
}

struct Renaming {
    id: u64,
    was: String,
    input: Entity<InputState>,
    _subscription: Subscription,
}

pub struct CheckpointsPanel {
    root: PathBuf,
    list: Option<Vec<Checkpoint>>,
    error: Option<String>,
    label: Entity<InputState>,
    busy: bool,
    renaming: Option<Renaming>,
    diff: Option<Diff>,
    focus_handle: FocusHandle,
    /// The rows drawn, only those in view: a year of compiles leaves thousands.
    rows: ListState,
    reading: Option<Task<()>>,
    diff_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<CheckpointsEvent> for CheckpointsPanel {}

impl Focusable for CheckpointsPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// The title a checkpoint without a label shows (2.8's `summaryTitle`).
pub fn summary_title(c: &Checkpoint, locale: Locale) -> String {
    let files: Vec<&str> = c.summary["files"]
        .as_array()
        .map(|f| f.iter().filter_map(|v| v.as_str()).collect())
        .unwrap_or_default();
    match (c.summary["kind"].as_str(), files.first()) {
        (Some("initial"), _) => K::CheckpointFirst.text(locale).to_owned(),
        (Some("edited"), Some(file)) => K::CheckpointEdited.fill(locale, &[("file", file)]),
        _ if files.len() == 1 => K::CheckpointUpdatedOne.text(locale).to_owned(),
        _ => K::CheckpointUpdatedMany.fill(locale, &[("n", &files.len())]),
    }
}

/// Lines added and removed, from the checkpoint's summary.
pub fn summary_counts(c: &Checkpoint) -> (u64, u64) {
    let n = |key: &str| c.summary[key].as_u64().unwrap_or(0);
    (n("added"), n("removed"))
}

/// The badge for an automatic or "Before …" checkpoint; a manual one has none.
pub fn reason_label(reason: Reason) -> Option<K> {
    match reason {
        Reason::Manual => None,
        Reason::BeforeAi => Some(K::CheckpointBeforeAi),
        Reason::BeforeRestore => Some(K::CheckpointBeforeRestore),
        Reason::BeforeTransfer => Some(K::CheckpointBeforeTemplate),
        Reason::Compile => Some(K::CheckpointAfterCompile),
    }
}

/// "30 Aug 2026" (zh-TW "2026 年 8 月 30 日") in local time, the list's day headings.
pub fn day_label(iso: &str, locale: Locale) -> String {
    chrono::DateTime::parse_from_rfc3339(iso).map_or_else(
        |_| iso.get(..10).unwrap_or(iso).to_owned(),
        |t| {
            t.with_timezone(&chrono::Local)
                .format(K::CheckpointDayFormat.text(locale))
                .to_string()
        },
    )
}

/// The list, newest first, under its days.
pub fn by_day(list: &[Checkpoint], locale: Locale) -> Vec<(String, Vec<&Checkpoint>)> {
    let mut out: Vec<(String, Vec<&Checkpoint>)> = Vec::new();
    for c in list {
        let day = day_label(&c.created_at, locale);
        match out.last_mut() {
            Some((d, group)) if *d == day => group.push(c),
            _ => out.push((day, vec![c])),
        }
    }
    out
}

/// Delete automatic checkpoints older than…: days, the menu item, the question, and what it says when
/// none are that old.
pub const AGES: [(u32, K, K, K); 4] = [
    (
        7,
        K::CheckpointOlderWeek,
        K::CheckpointDeleteOlderWeek,
        K::CheckpointNoneOlderWeek,
    ),
    (
        30,
        K::CheckpointOlderMonth,
        K::CheckpointDeleteOlderMonth,
        K::CheckpointNoneOlderMonth,
    ),
    (
        90,
        K::CheckpointOlderThreeMonths,
        K::CheckpointDeleteOlderThreeMonths,
        K::CheckpointNoneOlderThreeMonths,
    ),
    (
        365,
        K::CheckpointOlderYear,
        K::CheckpointDeleteOlderYear,
        K::CheckpointNoneOlderYear,
    ),
];

/// Whether the file exists on the checkpoint's side, so it can come back.
pub fn can_restore(kind: CompareKind, file: &FileChange) -> bool {
    match kind {
        CompareKind::Current => file.status != ChangeStatus::Added,
        CompareKind::Changes => file.status != ChangeStatus::Removed,
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The selected file's lines, left (older) to right (newer). Blocking.
fn file_view(
    root: &std::path::Path,
    kind: CompareKind,
    id: u64,
    previous: Option<u64>,
    file: &FileChange,
) -> FileView {
    if file.status == ChangeStatus::Untracked {
        return FileView::Untracked;
    }
    if file.binary {
        return FileView::Binary;
    }
    let from = |id: Option<u64>| match id {
        Some(id) => history::read_file(root, id, &file.path).map(|b| text(&b)),
        None => Ok(String::new()),
    };
    let sides = match kind {
        // the checkpoint → the disk
        CompareKind::Current => {
            let left = if file.status == ChangeStatus::Added {
                Ok(String::new())
            } else {
                from(Some(id))
            };
            let right = if file.status == ChangeStatus::Removed {
                Ok(String::new())
            } else {
                Ok(std::fs::read(root.join(&file.path))
                    .map_or_else(|_| String::new(), |b| text(&b)))
            };
            left.and_then(|l| right.map(|r| (l, r)))
        }
        // the checkpoint before → this one
        CompareKind::Changes => {
            let left = if file.status == ChangeStatus::Added {
                Ok(String::new())
            } else {
                from(previous)
            };
            let right = if file.status == ChangeStatus::Removed {
                Ok(String::new())
            } else {
                from(Some(id))
            };
            left.and_then(|l| right.map(|r| (l, r)))
        }
    };
    match sides {
        Ok((left, right)) => FileView::Lines(compare(&left, &right)),
        Err(err) => FileView::Failed(err.words()),
    }
}

impl CheckpointsPanel {
    pub fn new(root: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let label = cx.new(|cx| {
            InputState::new(window, cx).placeholder(tr(cx, K::CheckpointLabelPlaceholder))
        });
        let subscription = cx.subscribe_in(&label, window, |this, _, event: &InputEvent, _, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.save(cx);
            }
        });
        let mut panel = Self {
            root,
            list: None,
            error: None,
            label,
            busy: false,
            renaming: None,
            diff: None,
            focus_handle: cx.focus_handle(),
            rows: ListState::new(0, ListAlignment::Top, px(200.)),
            reading: None,
            diff_task: None,
            _subscriptions: vec![subscription],
        };
        panel.reload(cx);
        panel
    }

    /// Every checkpoint, newest first; `None` until read.
    pub fn checkpoints(&self) -> Option<&[Checkpoint]> {
        self.list.as_deref()
    }

    pub fn diff(&self) -> Option<&Diff> {
        self.diff.as_ref()
    }

    /// Reads the list again (a checkpoint saved elsewhere: before AI changes, after a compile).
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let read = cx.background_spawn(async move { history::list(&root) });
        self.reading = Some(cx.spawn(async move |this, cx| {
            let listed = read.await;
            let _ = this.update(cx, |this, cx| {
                match listed {
                    Ok(list) => {
                        this.list = Some(list);
                        this.error = None;
                    }
                    Err(err) => this.error = Some(err.words()),
                }
                this.reading = None;
                cx.notify();
            });
        }));
    }

    /// While the workspace saves or restores.
    pub fn set_busy(&mut self, busy: bool, cx: &mut Context<Self>) {
        self.busy = busy;
        cx.notify();
    }

    pub fn is_busy(&self) -> bool {
        self.busy
    }

    /// Save checkpoint: hands the label to the workspace, which saves the files first.
    pub fn save(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let label = self.label.read(cx).value().trim().to_owned();
        self.busy = true;
        cx.emit(CheckpointsEvent::Save(label));
        cx.notify();
    }

    #[cfg(test)]
    pub(crate) fn type_label(&mut self, label: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.label
            .update(cx, |i, cx| i.set_value(label.to_owned(), window, cx));
    }

    #[cfg(test)]
    pub(crate) fn typed_label(&self, cx: &App) -> String {
        self.label.read(cx).value().to_string()
    }

    /// The checkpoint labelled `label` is saved: the box is free for the next one's.
    pub(crate) fn label_used(&mut self, label: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.label.read(cx).value().trim() == label {
            self.label.update(cx, |i, cx| i.set_value("", window, cx));
        }
    }

    /// Runs `work` off the UI thread, then reads the list again; a failure is a toast.
    fn edit(
        &mut self,
        failure: K,
        work: impl FnOnce(&std::path::Path) -> Result<Option<UserNotice>, spectrum_git::GitError>
        + Send
        + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = self.root.clone();
        self.busy = true;
        cx.notify();
        let done = cx.background_spawn(async move { work(&root) });
        cx.spawn_in(window, async move |this, cx| {
            let done = done.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.busy = false;
                match done {
                    Ok(Some(notice)) => show_notice(window, cx, &notice, Tone::Success),
                    Ok(None) => {}
                    Err(err) => {
                        let notice = UserNotice::new(tr(cx, failure), err.words());
                        show_notice(window, cx, &notice, Tone::Error);
                    }
                }
                this.reload(cx);
            });
        })
        .detach();
    }

    pub fn begin_rename(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(c) = self.find(id).cloned() {
            self.rename(&c, window, cx);
        }
    }

    /// Opens `c`'s name field (also before the list has it: a toast's Name it).
    pub fn rename(&mut self, c: &Checkpoint, window: &mut Window, cx: &mut Context<Self>) {
        let id = c.id;
        let summary = summary_title(c, spectrum_ui::locale(cx));
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(summary)
                .default_value(c.label.clone())
        });
        input.update(cx, |i, cx| i.focus(window, cx));
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } | InputEvent::Blur => {
                    this.finish_rename(true, window, cx);
                }
                _ => {}
            },
        );
        self.renaming = Some(Renaming {
            id,
            was: c.label.clone(),
            input,
            _subscription: subscription,
        });
        cx.notify();
    }

    /// Keeps (Enter, leaving the field) or drops (Escape) the new name.
    pub fn finish_rename(&mut self, keep: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(renaming) = self.renaming.take() else {
            return;
        };
        cx.notify();
        let label = renaming.input.read(cx).value().trim().to_owned();
        let unchanged = renaming.was == label;
        if !keep || unchanged {
            return;
        }
        let id = renaming.id;
        self.edit(
            K::CheckpointCouldntRename,
            move |root| history::rename(root, id, &label).map(|_| None),
            window,
            cx,
        );
    }

    fn find(&self, id: u64) -> Option<&Checkpoint> {
        self.list.as_ref()?.iter().find(|c| c.id == id)
    }

    pub fn delete(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(number) = self.find(id).map(|c| c.number) else {
            return;
        };
        let this = cx.entity().downgrade();
        let question = tr_fill(cx, K::CheckpointDeleteQuestion, &[("number", &number)]);
        let (detail, delete) = (
            tr(cx, K::CheckpointDeleteDetail),
            tr(cx, K::CheckpointDelete),
        );
        confirm(
            window,
            cx,
            question,
            detail.into(),
            delete.into(),
            move |window, cx| {
                let _ = this.update(cx, |this, cx| {
                    this.edit(
                        K::CheckpointCouldntDelete,
                        move |root| history::delete(root, id).map(|()| None),
                        window,
                        cx,
                    );
                });
            },
        );
    }

    /// Delete automatic checkpoints older than… (V7): compiles' ones only, unless named.
    pub fn delete_older(
        &mut self,
        days: u32,
        question: K,
        none_older: K,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let this = cx.entity().downgrade();
        let locale = spectrum_ui::locale(cx);
        let (question, detail, delete) = (
            tr(cx, question),
            tr(cx, K::CheckpointDeleteOlderDetail),
            tr(cx, K::CheckpointDelete),
        );
        confirm(
            window,
            cx,
            question.into(),
            detail.into(),
            delete.into(),
            move |window, cx| {
                let _ = this.update(cx, |this, cx| {
                    this.edit(
                        K::CheckpointCouldntDeleteMany,
                        move |root| {
                            let removed = history::delete_automatic(root, days)?;
                            Ok(Some(match removed {
                                0 => UserNotice::new(none_older.text(locale), ""),
                                1 => UserNotice::new(K::CheckpointDeletedOne.text(locale), ""),
                                n => UserNotice::new(
                                    K::CheckpointDeletedMany.fill(locale, &[("n", &n)]),
                                    "",
                                ),
                            }))
                        },
                        window,
                        cx,
                    );
                });
            },
        );
    }

    /// Restore this checkpoint…: asks, then the workspace restores (after saving the open files).
    pub fn restore(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(number) = self.find(id).map(|c| c.number) else {
            return;
        };
        let this = cx.entity().downgrade();
        let question = tr_fill(cx, K::CheckpointRestoreQuestion, &[("number", &number)]);
        let (detail, restore) = (
            tr(cx, K::CheckpointRestoreDetail),
            tr(cx, K::CheckpointRestore),
        );
        ask(
            window,
            cx,
            question,
            detail.into(),
            restore.into(),
            move |_, cx| {
                let _ = this.update(cx, |this, cx| {
                    this.busy = true;
                    cx.emit(CheckpointsEvent::Restore {
                        id,
                        number,
                        file: None,
                    });
                    cx.notify();
                });
            },
        );
    }

    /// Compare with current / What changed: opens the sheet and reads its files.
    pub fn show_diff(&mut self, kind: CompareKind, id: u64, cx: &mut Context<Self>) {
        let Some(list) = &self.list else {
            return;
        };
        let Some(at) = list.iter().position(|c| c.id == id) else {
            return;
        };
        self.diff = Some(Diff {
            kind,
            checkpoint: list[at].clone(),
            previous: list.get(at + 1).cloned(),
            files: None,
            selected: None,
            view: FileView::Loading,
        });
        self.reload_diff(cx);
    }

    /// Reads the sheet's files again (after a restore), keeping the selected one where it's still there.
    pub fn reload_diff(&mut self, cx: &mut Context<Self>) {
        let Some(diff) = &self.diff else {
            return;
        };
        let (root, kind, id) = (self.root.clone(), diff.kind, diff.checkpoint.id);
        let read = cx.background_spawn(async move {
            match kind {
                CompareKind::Current => history::compare_with_current(&root, id),
                CompareKind::Changes => history::changes(&root, id),
            }
        });
        self.diff_task = Some(cx.spawn(async move |this, cx| {
            let files = read.await.map_err(|e| e.words());
            let _ = this.update(cx, |this, cx| {
                let Some(diff) = &mut this.diff else {
                    return;
                };
                let keep = diff
                    .selected
                    .clone()
                    .filter(|s| files.as_ref().is_ok_and(|f| f.iter().any(|c| &c.path == s)));
                let first = files
                    .as_ref()
                    .ok()
                    .and_then(|f| f.first())
                    .map(|c| c.path.clone());
                diff.files = Some(files);
                diff.selected = None;
                match keep.or(first) {
                    Some(path) => this.select_file(path, cx),
                    None => cx.notify(),
                }
            });
        }));
    }

    pub fn select_file(&mut self, path: String, cx: &mut Context<Self>) {
        let Some(diff) = &mut self.diff else {
            return;
        };
        let Some(file) = diff
            .files
            .as_ref()
            .and_then(|f| f.as_ref().ok())
            .and_then(|f| f.iter().find(|c| c.path == path))
            .cloned()
        else {
            return;
        };
        diff.selected = Some(path);
        diff.view = FileView::Loading;
        cx.notify();
        let (root, kind, id) = (self.root.clone(), diff.kind, diff.checkpoint.id);
        let previous = diff.previous.as_ref().map(|c| c.id);
        let read = cx.background_spawn(async move { file_view(&root, kind, id, previous, &file) });
        self.diff_task = Some(cx.spawn(async move |this, cx| {
            let view = read.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(diff) = &mut this.diff {
                    diff.view = view;
                }
                cx.notify();
            });
        }));
    }

    pub fn close_diff(&mut self, cx: &mut Context<Self>) {
        self.diff = None;
        self.diff_task = None;
        cx.notify();
    }

    /// Restore this file: asks, then the workspace restores it.
    pub fn restore_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(diff) = &self.diff else {
            return;
        };
        let Some(path) = diff.selected.clone() else {
            return;
        };
        let (id, number) = (diff.checkpoint.id, diff.checkpoint.number);
        let this = cx.entity().downgrade();
        let question = tr_fill(
            cx,
            K::CheckpointRestoreFileQuestion,
            &[("path", &path), ("number", &number)],
        );
        let (detail, restore) = (
            tr(cx, K::CheckpointRestoreFileDetail),
            tr(cx, K::CheckpointRestore),
        );
        ask(
            window,
            cx,
            question,
            detail.into(),
            restore.into(),
            move |_, cx| {
                let file = Some(path.clone());
                let _ = this.update(cx, |this, cx| {
                    this.busy = true;
                    cx.emit(CheckpointsEvent::Restore { id, number, file });
                    cx.notify();
                });
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn checkpoint(id: u64, at: &str, summary: serde_json::Value) -> Checkpoint {
        Checkpoint {
            id,
            number: id,
            created_at: at.into(),
            label: String::new(),
            reason: Reason::Manual,
            summary,
        }
    }

    #[test]
    fn titles_and_counts_come_from_the_summary() {
        let first = checkpoint(
            1,
            "2026-08-30T10:00:00.000Z",
            json!({"kind": "initial", "files": ["main.tex"], "added": 12, "removed": 0}),
        );
        let en = Locale::EnAu;
        assert_eq!(summary_title(&first, en), "First checkpoint");
        assert_eq!(summary_counts(&first), (12, 0));
        let edited = checkpoint(
            2,
            "2026-08-30T10:00:00.000Z",
            json!({"kind": "edited", "files": ["intro.tex"]}),
        );
        assert_eq!(summary_title(&edited, en), "Edited intro.tex");
        let many = checkpoint(
            3,
            "2026-08-30T10:00:00.000Z",
            json!({"kind": "updated", "files": ["a.tex", "b.tex"]}),
        );
        assert_eq!(summary_title(&many, en), "Updated 2 files");
        assert_eq!(
            summary_title(&checkpoint(4, "", json!({})), en),
            "Updated 0 files"
        );
        assert_eq!(summary_counts(&checkpoint(4, "", json!({}))), (0, 0));
    }

    #[test]
    fn the_list_groups_by_day_and_reasons_get_badges() {
        let list = [
            checkpoint(3, "2026-08-30T12:00:00.000Z", json!({})),
            checkpoint(2, "2026-08-30T11:00:00.000Z", json!({})),
            checkpoint(1, "2026-07-01T12:00:00.000Z", json!({})),
        ];
        let days = by_day(&list, Locale::EnAu);
        assert_eq!(days.len(), 2);
        assert_eq!(days[0].1.len(), 2);
        assert!(days[1].0.ends_with("2026"), "{}", days[1].0);
        assert_eq!(day_label("not a time", Locale::EnAu), "not a time");
        assert!(
            day_label("2026-07-01T12:00:00.000Z", Locale::ZhTw).starts_with("2026 年 7 月"),
            "{}",
            day_label("2026-07-01T12:00:00.000Z", Locale::ZhTw)
        );
        assert_eq!(reason_label(Reason::Manual), None);
        assert_eq!(
            reason_label(Reason::Compile),
            Some(K::CheckpointAfterCompile)
        );
    }

    #[test]
    fn the_sheet_reads_both_sides_and_says_when_it_cannot() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(root.join("main.tex"), "one\ntwo\n").unwrap();
        std::fs::write(root.join("logo.png"), [0u8, 159, 146, 150]).unwrap();
        let first = history::create(root, "", Reason::Manual)
            .unwrap()
            .checkpoint;
        std::fs::write(root.join("main.tex"), "one\nthree\n").unwrap();
        std::fs::write(root.join("new.tex"), "fresh\n").unwrap();
        std::fs::write(root.join("logo.png"), [1u8, 0, 2]).unwrap();
        let second = history::create(root, "", Reason::Manual)
            .unwrap()
            .checkpoint;
        std::fs::write(root.join("main.tex"), "one\nfour\n").unwrap();

        let changed = history::changes(root, second.id).unwrap();
        let main = changed.iter().find(|c| c.path == "main.tex").unwrap();
        let view = file_view(root, CompareKind::Changes, second.id, Some(first.id), main);
        assert_eq!(
            view,
            FileView::Lines(vec![
                CompareLine::Same("one".into()),
                CompareLine::Removed("two".into()),
                CompareLine::Added("three".into()),
            ])
        );
        let added = changed.iter().find(|c| c.path == "new.tex").unwrap();
        assert!(can_restore(CompareKind::Changes, added));
        let logo = changed.iter().find(|c| c.path == "logo.png").unwrap();
        assert_eq!(
            file_view(root, CompareKind::Changes, second.id, Some(first.id), logo),
            FileView::Binary
        );

        let now = history::compare_with_current(root, first.id).unwrap();
        let main = now.iter().find(|c| c.path == "main.tex").unwrap();
        let FileView::Lines(lines) = file_view(root, CompareKind::Current, first.id, None, main)
        else {
            panic!("lines");
        };
        assert!(lines.contains(&CompareLine::Added("four".into())));
        let added = now.iter().find(|c| c.path == "new.tex").unwrap();
        assert!(!can_restore(CompareKind::Current, added));
    }
}
