//! Saving as you go, the preview's compiles, and Insert, Export and Delete (2.8's `ComposerApp.tsx`).
//! File IO and compiles run off the UI thread.

use super::{CompileDiagram, ComposerEvent, ComposerView, Disk, Editor, SaveDiagram};
use crate::files::{self, Saved};
use crate::format::DiagramLanguage;
use crate::preview::{PreviewJob, PreviewStatus, draw_page, page_png};
use gpui_kit::{AppContext as _, Context, Task, Window};
use spectrum_core::UserNotice;
use spectrum_ui::{Tone, show_notice};

/// The preview's picture, in pixels per point: sharp on a 2× screen at the pane's size.
const PREVIEW_SCALE: f32 = 3.;

impl ComposerView {
    pub(crate) fn on_save(&mut self, _: &SaveDiagram, window: &mut Window, cx: &mut Context<Self>) {
        self.refresh(window, cx);
    }

    pub(crate) fn on_compile(
        &mut self,
        _: &CompileDiagram,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.compile(window, cx);
    }

    /// Saves what's here, only over the text the file was opened or last saved as. `overwrite`:
    /// over whatever is on disk now (or the file made again). Resolves to whether it's saved.
    pub fn save(
        &mut self,
        overwrite: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<bool> {
        let root = self.options.root.clone();
        let Some(editor) = self.editor_mut() else {
            return Task::ready(true);
        };
        if editor.gone {
            return Task::ready(true);
        }
        if !overwrite
            && (!editor.session.is_changed() || editor.disk != Disk::InStep || editor.saving)
        {
            return Task::ready(!editor.session.is_changed());
        }
        let text = editor.session.file_text();
        if !overwrite && text == editor.on_disk {
            editor.session.mark_saved();
            return Task::ready(true);
        }
        editor.saving = true;
        let rel = editor.rel.clone();
        let base = (!overwrite).then(|| editor.on_disk.clone());
        let write = {
            let (rel, text) = (rel.clone(), text.clone());
            cx.background_spawn(async move { files::save(&root, &rel, &text, base.as_deref()) })
        };
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let written = write.await;
            this.update_in(cx, |this, window, cx| {
                let Some(editor) = this.editor_mut().filter(|e| e.rel == rel) else {
                    return false;
                };
                editor.saving = false;
                let saved = match written {
                    Ok(Saved::Written) => {
                        editor.disk = Disk::InStep;
                        // typed on while it was being written: the next save takes that
                        if editor.session.file_text() == text {
                            editor.session.mark_saved();
                        }
                        editor.on_disk = text;
                        cx.emit(ComposerEvent::Saved(rel));
                        true
                    }
                    Ok(Saved::ChangedOutside) => {
                        editor.disk = Disk::ChangedOutside;
                        false
                    }
                    Ok(Saved::DeletedOutside) => {
                        editor.disk = Disk::DeletedOutside;
                        false
                    }
                    Err(why) => {
                        let notice =
                            UserNotice::new(format!("Couldn’t save {}", files::name_of(&rel)), why);
                        show_notice(window, cx, &notice, Tone::Error);
                        false
                    }
                };
                cx.notify();
                saved
            })
            .unwrap_or(false)
        })
    }

    /// Save, and for TikZ and Typst compile the preview too.
    pub(crate) fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mermaid = self
            .editor()
            .is_some_and(|e| e.session.language() == DiagramLanguage::Mermaid);
        if mermaid {
            self.save(false, window, cx).detach();
        } else {
            self.compile(window, cx);
        }
    }

    /// Saves, then compiles the saved file; a newer compile stops the one before.
    pub(crate) fn compile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let compiler = self.options.compiler.clone();
        let typst_version = self.options.typst_version.clone();
        let root = self.options.root.clone();
        let Some(editor) = self.editor_mut() else {
            return;
        };
        if editor.gone || editor.session.language() == DiagramLanguage::Mermaid {
            return;
        }
        editor.compile_run += 1;
        let mine = editor.compile_run;
        editor.preview.status = PreviewStatus::Compiling;
        let job = PreviewJob {
            root,
            rel: editor.rel.clone(),
            language: editor.session.language(),
            typst_version,
        };
        let saving = self.save(false, window, cx);
        let task = cx.spawn_in(window, async move |this, cx| {
            let saved = saving.await;
            let ready = this
                .update(cx, |this, cx| {
                    let editor = this.editor_mut().filter(|e| e.compile_run == mine)?;
                    if !saved {
                        // nothing new to compile: the last picture stands
                        editor.preview.status = if editor.preview.pdf.is_some() {
                            PreviewStatus::Ok
                        } else {
                            PreviewStatus::Idle
                        };
                        cx.notify();
                        return None;
                    }
                    Some(editor.on_disk.clone())
                })
                .ok()
                .flatten();
            let Some(source) = ready else {
                return;
            };
            let outcome = compiler.compile(job).await;
            if outcome.stopped {
                return;
            }
            let page = match &outcome.pdf {
                Some(pdf) => draw_page(pdf, PREVIEW_SCALE).await.ok(),
                None => None,
            };
            let _ = this.update(cx, |this, cx| {
                let Some(editor) = this.editor_mut().filter(|e| e.compile_run == mine) else {
                    return;
                };
                let drawn = outcome.pdf.is_some();
                editor.preview.take(outcome, source);
                if drawn {
                    editor.preview.page = page;
                }
                cx.notify();
            });
        });
        if let Some(editor) = self.editor_mut() {
            editor.compile_task = Some(task);
        }
        cx.notify();
    }

    /// Keep this version, or Save it again: over whatever is on disk now.
    pub(crate) fn keep_mine(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let saving = self.save(true, window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if saving.await {
                let _ = this.update_in(cx, super::ComposerView::refresh);
            }
        })
        .detach();
    }

    /// Open the changed file: what's on disk replaces what's here.
    pub(crate) fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(rel) = self.file().map(str::to_owned) {
            self.open(rel, window, cx);
        }
    }

    /// The window is closing: what isn't saved is written now, and a save the file refused
    /// (changed outside) is kept beside it.
    pub fn flush(&mut self) {
        let root = self.options.root.clone();
        let Some(editor) = self.editor_mut() else {
            return;
        };
        self_stop(editor);
        if editor.gone || !editor.session.is_changed() {
            return;
        }
        let text = editor.session.file_text();
        if let Ok(Saved::Written) = files::save(&root, &editor.rel, &text, Some(&editor.on_disk)) {
            editor.on_disk = text;
            editor.session.mark_saved();
        } else {
            let when = chrono::Local::now().format("%Y-%m-%d %H%M%S").to_string();
            let copy = files::conflict_copy(&editor.rel, &when);
            if let Err(error) = files::create(&root, &copy, &text) {
                tracing::error!(%error, file = %copy, "couldn't keep the unsaved diagram");
            }
        }
    }

    /// Insert as figure: saved first, then handed to the editor's Insert figure.
    pub(crate) fn insert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else {
            return;
        };
        let (rel, language) = (editor.rel.clone(), editor.session.language());
        if language == DiagramLanguage::Mermaid {
            let notice = UserNotice::new(
                "Mermaid diagrams can’t be inserted in this build yet",
                "They go in as a picture, which Graphs & Flow draws.",
            );
            show_notice(window, cx, &notice, Tone::Info);
            return;
        }
        let saving = self.save(false, window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if !saving.await {
                return;
            }
            let _ = this.update_in(cx, |_, window, cx| {
                cx.emit(ComposerEvent::Insert { rel, language });
                let notice = UserNotice::new("The figure is ready in Insert figure.", "");
                show_notice(window, cx, &notice, Tone::Success);
            });
        })
        .detach();
    }

    /// Export the last good preview as a PDF or a PNG image, where the user says.
    pub(crate) fn export(&mut self, png: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else {
            return;
        };
        let Some(pdf) =
            editor.preview.pdf.clone().filter(|_| {
                editor.preview.exportable(&editor.on_disk) && !editor.session.is_changed()
            })
        else {
            let notice = UserNotice::new(
                "Compile the current diagram successfully before exporting.",
                "",
            );
            show_notice(window, cx, &notice, Tone::Info);
            return;
        };
        let name = format!(
            "{}.{}",
            files::stem_of(&editor.rel),
            if png { "png" } else { "pdf" }
        );
        let asked = cx.prompt_for_new_path(&self.options.root, Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(to))) = asked.await else {
                return;
            };
            let written = if png {
                match page_png(&pdf).await {
                    Ok(bytes) => std::fs::write(&to, bytes).map_err(|e| e.to_string()),
                    Err(why) => Err(why),
                }
            } else {
                std::fs::copy(&pdf, &to)
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            };
            let _ = this.update_in(cx, |_, window, cx| {
                let (notice, tone) = match written {
                    Ok(()) => (
                        UserNotice::new(format!("Exported {name}."), ""),
                        Tone::Success,
                    ),
                    Err(why) => (
                        UserNotice::new(format!("Couldn’t export {name}"), why),
                        Tone::Error,
                    ),
                };
                show_notice(window, cx, &notice, tone);
            });
        })
        .detach();
    }

    /// Delete this diagram, after asking: its file, the PDF or PNG made from it beside it, and its
    /// folder when nothing else is left there. Then the gallery, for a diagram that is wanted.
    pub(crate) fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(rel) = self.editor().map(|e| e.rel.clone()) else {
            return;
        };
        let root = self.options.root.clone();
        let planning = {
            let (root, rel) = (root.clone(), rel.clone());
            cx.background_spawn(async move { files::delete_plan(&root, &rel) })
        };
        let bin = if cfg!(windows) { "Recycle Bin" } else { "Bin" };
        cx.spawn_in(window, async move |this, cx| {
            let plan = planning.await;
            let view = this.clone();
            let _ = this.update_in(cx, |_, window, cx| {
                let name = files::name_of(&rel).to_owned();
                spectrum_ui::confirm(
                    window,
                    cx,
                    format!("Delete “{name}”?"),
                    files::delete_message(&plan, bin),
                    "Delete".into(),
                    move |window, cx| {
                        let _ = view.update(cx, |this, cx| {
                            this.delete_now(plan.clone(), window, cx);
                        });
                    },
                );
            });
        })
        .detach();
    }

    fn delete_now(&mut self, plan: files::DeletePlan, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.options.root.clone();
        self.options.compiler.stop();
        let Some(editor) = self.editor_mut() else {
            return;
        };
        editor.gone = true;
        self_stop(editor);
        let (rel, name) = (editor.rel.clone(), files::name_of(&editor.rel).to_owned());
        let deleting = cx.background_spawn(async move { files::delete(&root, &plan) });
        cx.spawn_in(window, async move |this, cx| {
            let deleted = deleting.await;
            let _ = this.update_in(cx, |this, window, cx| match deleted {
                Ok(()) => {
                    cx.emit(ComposerEvent::Saved(rel));
                    show_notice(
                        window,
                        cx,
                        &UserNotice::new(format!("Deleted {name}."), ""),
                        Tone::Success,
                    );
                    this.show_gallery(window, cx);
                }
                Err(why) => {
                    if let Some(editor) = this.editor_mut() {
                        editor.gone = false;
                    }
                    let notice = UserNotice::new(format!("Couldn’t delete {name}"), why);
                    show_notice(window, cx, &notice, Tone::Error);
                }
            });
        })
        .detach();
    }
}

/// Drops the timers and the compile of a diagram that is closing or gone.
fn self_stop(editor: &mut Editor) {
    editor.reparse_task = None;
    editor.commit_task = None;
    editor.refresh_task = None;
    editor.compile_task = None;
}
