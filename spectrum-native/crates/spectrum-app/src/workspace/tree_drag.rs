//! Dragging in the Files tree (2.8's `FileTree.tsx`): a row dropped on a folder moves into it, one
//! dropped on a file goes before it (in that file's folder), and the folder keeps that order (F7).
//! Files dragged in from Finder or Explorer are copied into the folder they land on, under names
//! that never replace one already there (F8). Moves go through rename's path: its reference
//! rewriting and "Before updating references" checkpoint (F15).

use super::WorkspaceView;
use super::file_order;
use super::files::{FileItem, after_move, main_after_move};
use crate::file_ops;
use crate::todos::DragGhost;
use gpui_kit::{
    AppContext as _, Context, Div, DragMoveEvent, ExternalPaths, InteractiveElement as _,
    ParentElement as _, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _,
    Window, div, prelude::FluentBuilder as _, px,
};
use spectrum_core::UserNotice;
use spectrum_theme::SpectrumTheme;
use spectrum_ui::{Tone, show_notice};
use std::path::{Path, PathBuf};

/// A Files row being dragged: its project path.
pub(super) struct DraggedFile(PathBuf);

/// What a drop would do, drawn on the row it names: a ring round a folder taking it, or a line
/// above the row it would go before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum DropHint {
    Into(PathBuf),
    Before(PathBuf),
}

fn folder_of(rel: &Path) -> PathBuf {
    rel.parent().map(Path::to_path_buf).unwrap_or_default()
}

impl WorkspaceView {
    /// A Files row with its drag and drops. `draggable`: off while filtering (the rows aren't
    /// in their folders' order then).
    pub(super) fn drag_row(
        &self,
        row: Stateful<Div>,
        item: &FileItem,
        draggable: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let rel = item.rel.clone();
        let is_dir = item.is_dir();
        let folder = if is_dir { rel.clone() } else { folder_of(&rel) };
        let before = (!is_dir).then(|| item.label.clone());
        // a row from the tree goes into a folder or before a file; files from outside go into
        // the folder of the row they're over
        let inside = if is_dir {
            DropHint::Into(rel.clone())
        } else {
            DropHint::Before(rel.clone())
        };
        let outside = DropHint::Into(folder.clone());
        let accent = theme.accent;
        let mark = self
            .tree_drop
            .as_ref()
            .filter(|_| cx.has_active_drag())
            .and_then(|(_, hint)| match hint {
                DropHint::Into(p) if *p == rel => Some(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(accent),
                ),
                DropHint::Before(p) if *p == rel => Some(
                    div()
                        .absolute()
                        .top(px(-2.))
                        .left(px(4.))
                        .right(px(4.))
                        .h(px(2.))
                        .rounded_full()
                        .bg(accent),
                ),
                _ => None,
            });
        let ghost: SharedString = item.label.clone().into();
        let (row_a, row_b) = (rel.clone(), rel.clone());
        let into = folder.clone();
        row.relative()
            .when(draggable, |r| {
                r.on_drag(DraggedFile(rel.clone()), move |_, _, _, cx| {
                    cx.new(|_| DragGhost(ghost.clone()))
                })
            })
            .on_drag_move(
                cx.listener(move |this, e: &DragMoveEvent<DraggedFile>, _, cx| {
                    let over = e.bounds.contains(&e.event.position);
                    this.hint_drop(over, &row_a, &inside, cx);
                }),
            )
            .on_drag_move(
                cx.listener(move |this, e: &DragMoveEvent<ExternalPaths>, _, cx| {
                    let over = e.bounds.contains(&e.event.position);
                    this.hint_drop(over, &row_b, &outside, cx);
                }),
            )
            .on_drop(cx.listener(move |this, d: &DraggedFile, window, cx| {
                this.drop_in_tree(&d.0, &folder, before.as_deref(), window, cx);
            }))
            .on_drop(cx.listener(move |this, p: &ExternalPaths, window, cx| {
                this.tree_drop = None;
                this.copy_in(&into, p.paths().to_vec(), window, cx);
            }))
            .children(mark)
    }

    /// The list's empty space: drops there go to the project's top.
    pub(super) fn drop_on_list(list: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        list.on_drop(cx.listener(|this, d: &DraggedFile, window, cx| {
            this.drop_in_tree(&d.0, Path::new(""), None, window, cx);
        }))
        .on_drop(cx.listener(|this, p: &ExternalPaths, window, cx| {
            this.tree_drop = None;
            this.copy_in(Path::new(""), p.paths().to_vec(), window, cx);
        }))
    }

    /// The row under the pointer names the hint; the row that named it takes it back when the
    /// pointer leaves (every row hears every move).
    fn hint_drop(&mut self, over: bool, row: &Path, hint: &DropHint, cx: &mut Context<Self>) {
        let next = if over {
            Some((row.to_path_buf(), hint.clone()))
        } else if self.tree_drop.as_ref().is_some_and(|(r, _)| r == row) {
            None
        } else {
            return;
        };
        if self.tree_drop != next {
            self.tree_drop = next;
            cx.notify();
        }
    }

    /// `from` dropped into `folder`, before its row named `before` (else last): 2.8's `move`.
    /// Nothing happens for a folder dropped into itself or for a drop where it already is.
    pub(super) fn drop_in_tree(
        &mut self,
        from: &Path,
        folder: &Path,
        before: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tree_drop = None;
        cx.notify();
        let Some(name) = from.file_name() else {
            return;
        };
        let label = name.to_string_lossy().into_owned();
        let to = folder.join(name);
        if folder.starts_with(from)
            || before == Some(label.as_str())
            || (to == from && before.is_none())
        {
            return;
        }
        if to != from && self.items.iter().any(|i| i.rel == to) {
            use spectrum_i18n::shell::Key as K;
            let title = if folder.as_os_str().is_empty() {
                spectrum_ui::tr_fill(cx, K::AlreadyInProjectFolder, &[("name", &label)])
            } else {
                spectrum_ui::tr_fill(
                    cx,
                    K::AlreadyInFolder,
                    &[
                        ("name", &label),
                        ("folder", &super::compile::slashed(folder)),
                    ],
                )
            };
            let notice = UserNotice::new(title, spectrum_ui::tr(cx, K::RenameOneFirst));
            show_notice(window, cx, &notice, Tone::Error);
            return;
        }
        let shown: Vec<String> = self
            .items
            .iter()
            .filter(|i| i.rel.parent() == Some(folder))
            .map(|i| i.label.clone())
            .collect();
        let placed = Some((shown, before.map(str::to_owned)));
        self.move_path(from.to_path_buf(), to, placed, window, cx);
    }

    /// Renames or moves `from` to `to` after saving the open files, through `file_ops::rename`
    /// (its reference rewriting and checkpoint), then keeps the folder order: `placed` is a
    /// drop's `(names its folder shows, the one it goes before)`; `None` is a rename in place.
    pub(super) fn move_path(
        &mut self,
        from: PathBuf,
        to: PathBuf,
        placed: Option<(Vec<String>, Option<String>)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let saved = self.save_all(window, cx);
        if from != to {
            self.held.push((from.clone(), Some(to.clone())));
        }
        let root = self.root.clone();
        let task = cx.spawn_in(window, async move |this, cx| {
            saved.await;
            let (job_from, job_to) = (from.clone(), to.clone());
            let done = cx
                .background_executor()
                .spawn(async move {
                    if job_from != job_to {
                        file_ops::rename(&root, &job_from, &job_to)?;
                    }
                    let placed = placed
                        .as_ref()
                        .map(|(shown, before)| (shown.as_slice(), before.as_deref()));
                    // the move is made: an order that can't be kept is only said
                    Ok(file_order::record_move(&root, &job_from, &job_to, placed))
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                match done {
                    Ok(order) => {
                        if from != to {
                            this.followed_move(&from, &to, window, cx);
                        }
                        if let Err(notice) = order {
                            show_notice(window, cx, &notice, Tone::Error);
                        }
                        this.reveal(&to, cx);
                        this.selected = Some(to);
                        this.refresh(window, cx);
                    }
                    Err(notice) => show_notice(window, cx, &notice, Tone::Error),
                }
                // what was typed meanwhile is saved, under the name the file has now
                if let Some(at) = this.held.iter().position(|(held, _)| *held == from) {
                    this.held.remove(at);
                }
                this.save_all(window, cx).detach();
            });
        });
        task.detach();
    }

    /// Open tabs, to-dos, the file showing, the main file and the PDF's document follow a rename or move.
    fn followed_move(
        &mut self,
        from: &Path,
        to: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.doc_renamed(from, to, window, cx);
        self.todos_follow_rename(from, to, cx);
        for file in [&mut self.open_file, &mut self.pdf_doc] {
            if let Some(now) = file.as_ref().and_then(|f| after_move(f, from, to)) {
                *file = Some(now);
            }
        }
        let main = self.main_file.as_deref();
        if let Some(main) = main.and_then(|m| main_after_move(m, from, to)) {
            self.main_file = Some(main);
        }
        // the to-dos name pages by the main file
        self.todo_settings(cx);
    }
}
