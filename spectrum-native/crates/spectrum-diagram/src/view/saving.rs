//! Saving as you go, the preview's compiles, and Insert, Export and Delete (2.8's `ComposerApp.tsx`).
//! File IO and compiles run off the UI thread.

use super::{CompileDiagram, ComposerEvent, ComposerView, Disk, Editor, SaveDiagram};
use crate::files::{self, Saved};
use crate::format::DiagramLanguage;
use crate::i18n::{t, tf};
use crate::preview::{PreviewJob, PreviewStatus, draw_mermaid, draw_page, page_png};
use crate::studios::graphs::mermaid::Picture;
use futures::FutureExt as _;
use gpui_kit::{AppContext as _, Context, PromptButton, PromptLevel, Task, Window};
use spectrum_core::{UserNotice, write_atomic};
use spectrum_ui::i18n::diagram::Key;
use spectrum_ui::{Tone, show_notice};
use std::path::{Path, PathBuf};
use std::sync::Arc;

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
        self.take_typed(window, cx);
        let root = self.options.root.clone();
        let Some(editor) = self.editor_mut() else {
            return Task::ready(true);
        };
        if editor.gone {
            return Task::ready(true);
        }
        // one at a time: this one starts from what that one leaves on disk
        if let Some(running) = editor.saving.clone() {
            return cx.spawn_in(window, async move |this, cx| {
                running.await;
                match this.update_in(cx, |this, window, cx| this.save(overwrite, window, cx)) {
                    Ok(saving) => saving.await,
                    Err(_) => false,
                }
            });
        }
        if !overwrite && (!editor.session.is_changed() || editor.disk != Disk::InStep) {
            return Task::ready(!editor.session.is_changed());
        }
        let text = editor.session.file_text();
        if !overwrite && text == editor.on_disk {
            editor.session.mark_saved();
            return Task::ready(true);
        }
        let rel = editor.rel.clone();
        let base = (!overwrite).then(|| editor.on_disk.clone());
        let write = {
            let (rel, text) = (rel.clone(), text.clone());
            cx.background_spawn(async move { files::save(&root, &rel, &text, base.as_deref()) })
        };
        cx.notify();
        let saving = cx
            .spawn_in(window, async move |this, cx| {
                let written = write.await;
                this.update_in(cx, |this, window, cx| {
                    let Some(editor) = this.editor_mut().filter(|e| e.rel == rel) else {
                        return false;
                    };
                    editor.saving = None;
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
                            let notice = UserNotice::new(
                                tf(Key::CouldntSave, &[("name", &files::name_of(&rel))]),
                                why,
                            );
                            show_notice(window, cx, &notice, Tone::Error);
                            false
                        }
                    };
                    cx.notify();
                    saved
                })
                .unwrap_or(false)
            })
            .shared();
        // it ends on its own, whoever asked for it stops waiting (a newer compile)
        cx.spawn({
            let saving = saving.clone();
            async move |_, _| {
                saving.await;
            }
        })
        .detach();
        if let Some(editor) = self.editor_mut() {
            editor.saving = Some(saving.clone());
        }
        cx.spawn(async move |_, _| saving.await)
    }

    /// Save and compile the preview.
    pub(crate) fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.compile(window, cx);
    }

    /// Saves, then compiles the saved file. A newer request replaces the previous preview task.
    pub(crate) fn compile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_data(true, cx);
        let compiler = self.options.compiler.clone();
        let typst_version = self.options.typst_version.clone();
        let root = self.options.root.clone();
        let dark = self.prefs.dark;
        let Some(editor) = self.editor_mut() else {
            return;
        };
        let mermaid = editor.session.language() == DiagramLanguage::Mermaid;
        // The in-flight Mermaid save renders when it finishes and picks up edits made meanwhile.
        if editor.gone || (mermaid && editor.saving.is_some()) {
            return;
        }
        editor.compile_run += 1;
        let mine = editor.compile_run;
        let document = editor.code.downgrade();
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
            let same_run =
                |editor: &&mut Editor| editor.compile_run == mine && editor.code == document;
            let ready = this
                .update_in(cx, |this, window, cx| {
                    let editor = this.editor_mut().filter(same_run)?;
                    if !saved {
                        if mermaid {
                            editor.preview.status = PreviewStatus::Failed;
                            editor.preview.failure = Some(t(Key::SaveMermaidFirst).into());
                        } else {
                            // nothing new to compile: the last picture stands
                            editor.preview.status = if editor.preview.pdf.is_some() {
                                PreviewStatus::Ok
                            } else {
                                PreviewStatus::Idle
                            };
                        }
                        cx.notify();
                        return None;
                    }
                    if mermaid && editor.session.is_changed() {
                        this.refresh(window, cx);
                        return None;
                    }
                    let code = mermaid.then(|| editor.session.code().to_owned());
                    Some((editor.on_disk.clone(), code))
                })
                .ok()
                .flatten();
            let Some((source, code)) = ready else {
                return;
            };
            if let Some(code) = code {
                let result =
                    draw_mermaid(compiler.as_ref(), code, dark, cx.background_executor()).await;
                let _ = this.update(cx, |this, cx| {
                    if let Some(editor) = this.editor_mut().filter(same_run) {
                        editor.preview.take_mermaid(result, source);
                        cx.notify();
                    }
                });
                return;
            }
            let outcome = compiler.compile(job).await;
            if outcome.stopped {
                return;
            }
            let page = match &outcome.pdf {
                Some(pdf) => draw_page(pdf, PREVIEW_SCALE).await.ok(),
                None => None,
            };
            let _ = this.update(cx, |this, cx| {
                let Some(editor) = this.editor_mut().filter(same_run) else {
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
    /// (changed outside) is kept beside it, once. Returns the file and why when neither could
    /// be done: the drawing is only in this window then.
    pub fn flush(&mut self) -> Option<(PathBuf, String)> {
        let root = self.options.root.clone();
        let editor = self.editor_mut()?;
        self_stop(editor);
        editor.take_typed();
        if editor.gone || !editor.session.is_changed() {
            return None;
        }
        let text = editor.session.file_text();
        if editor.kept.as_ref() == Some(&text) {
            return None;
        }
        match files::save(&root, &editor.rel, &text, Some(&editor.on_disk)) {
            Ok(Saved::Written) => {
                editor.on_disk = text;
                editor.session.mark_saved();
                return None;
            }
            // a window that stays open shows what happened to its file
            Ok(Saved::ChangedOutside) => editor.disk = Disk::ChangedOutside,
            Ok(Saved::DeletedOutside) => editor.disk = Disk::DeletedOutside,
            Err(_) => {}
        }
        let when = chrono::Local::now().format("%Y-%m-%d %H%M%S").to_string();
        match files::keep_copy(&root, &editor.rel, &text, &when) {
            Ok(_) => {
                editor.kept = Some(text);
                None
            }
            Err(error) => {
                tracing::error!(%error, file = %editor.rel, "couldn't keep the unsaved diagram");
                Some((root.join(&editor.rel), error))
            }
        }
    }

    /// [`Self::flush`] where there is a window to say it in. False: the drawing couldn't be
    /// written or kept, so what was about to close or leave it shouldn't.
    pub(crate) fn flush_or_say(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((file, why)) = self.flush() else {
            return true;
        };
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let notice = UserNotice::new(tf(Key::CouldntSave, &[("name", &name)]), why);
        show_notice(window, cx, &notice, Tone::Error);
        cx.notify();
        false
    }

    /// The close button: [`Self::flush`], and where the drawing couldn't be written or kept the
    /// window stays and asks, since nothing else would let it go. Only "Close without saving"
    /// closes it then; Return and Escape keep it.
    pub(crate) fn close_or_ask(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((file, why)) = self.flush() else {
            return true;
        };
        cx.notify();
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let answer = window.prompt(
            PromptLevel::Critical,
            &tf(Key::CouldntSave, &[("name", &name)]),
            Some(&tf(Key::ClosingLosesChanges, &[("reason", &why)])),
            &[
                PromptButton::ok(t(Key::Cancel)),
                PromptButton::new(t(Key::CloseWithoutSaving)),
            ],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if answer.await != Ok(1) {
                return;
            }
            let _ = this.update_in(cx, |this, window, _| {
                // nothing writes it on the way out
                if let Some(editor) = this.editor_mut() {
                    editor.gone = true;
                }
                window.remove_window();
            });
        })
        .detach();
        false
    }

    /// Insert as figure: saved first, then handed to the editor's Insert figure.
    pub(crate) fn insert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else {
            return;
        };
        let (rel, language) = (editor.rel.clone(), editor.session.language());
        if language == DiagramLanguage::Mermaid {
            self.insert_mermaid(window, cx);
            return;
        }
        let saving = self.save(false, window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if !saving.await {
                return;
            }
            let _ = this.update_in(cx, |_, window, cx| emit_insert(rel, language, window, cx));
        })
        .detach();
    }

    fn insert_mermaid(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else {
            return;
        };
        let Some(picture) = current_mermaid(editor) else {
            show_notice(window, cx, &render_notice(editor, false), Tone::Info);
            return;
        };
        let root = self.options.root.clone();
        let rel = editor.rel.clone();
        let source = editor.on_disk.clone();
        let (extension, _) = figure_bytes(&picture);
        let figure = Path::new(&rel)
            .with_extension(extension)
            .to_string_lossy()
            .replace('\\', "/");
        let writing = {
            let (figure, rel, source) = (figure.clone(), rel.clone(), source.clone());
            cx.background_spawn(async move {
                if files::read(&root, &rel)? != source {
                    return Err(t(Key::MermaidChangedOnDisk).into());
                }
                write_atomic(&root.join(&figure), figure_bytes(&picture).1)
                    .map_err(|e| e.to_string())
            })
        };
        cx.spawn_in(window, async move |this, cx| {
            let written = writing.await;
            let _ = this.update_in(cx, |this, window, cx| match written {
                Ok(()) => {
                    cx.emit(ComposerEvent::Saved(figure.clone()));
                    if this.editor().is_some_and(|editor| {
                        editor.rel == rel
                            && editor.on_disk == source
                            && !editor.session.is_changed()
                    }) {
                        emit_insert(figure, DiagramLanguage::Mermaid, window, cx);
                    }
                }
                Err(why) => show_notice(
                    window,
                    cx,
                    &UserNotice::new(t(Key::CouldntWriteMermaid), why),
                    Tone::Error,
                ),
            });
        })
        .detach();
    }

    /// Export the last good preview as a PDF or a PNG image, where the user says.
    pub(crate) fn export(&mut self, png: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else {
            return;
        };
        let mermaid = editor.session.language() == DiagramLanguage::Mermaid;
        let picture = current_mermaid(editor);
        let pdf =
            editor.preview.pdf.clone().filter(|_| {
                editor.preview.exportable(&editor.on_disk) && !editor.session.is_changed()
            });
        if picture.is_none() && pdf.is_none() {
            let notice = if mermaid {
                render_notice(editor, true)
            } else {
                UserNotice::new(t(Key::CompileBeforeExport), "")
            };
            show_notice(window, cx, &notice, Tone::Info);
            return;
        }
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
            let written = if let Some(picture) = picture {
                cx.background_executor()
                    .spawn(async move {
                        let bytes = if png {
                            &picture.png
                        } else {
                            picture.pdf.as_ref().map_err(ToString::to_string)?
                        };
                        write_atomic(&to, bytes).map_err(|e| e.to_string())
                    })
                    .await
            } else if let Some(pdf) = pdf {
                let bytes = if png {
                    Some(page_png(&pdf).await)
                } else {
                    None
                };
                cx.background_executor()
                    .spawn(async move {
                        match bytes {
                            Some(bytes) => std::fs::write(&to, bytes?).map_err(|e| e.to_string()),
                            None => std::fs::copy(&pdf, &to)
                                .map(|_| ())
                                .map_err(|e| e.to_string()),
                        }
                    })
                    .await
            } else {
                return;
            };
            let _ = this.update_in(cx, |_, window, cx| {
                let (notice, tone) = match written {
                    Ok(()) => (
                        UserNotice::new(tf(Key::Exported, &[("name", &name)]), ""),
                        Tone::Success,
                    ),
                    Err(why) => (
                        UserNotice::new(tf(Key::CouldntExport, &[("name", &name)]), why),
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
        let bin = t(if cfg!(windows) {
            Key::RecycleBin
        } else {
            Key::Bin
        });
        cx.spawn_in(window, async move |this, cx| {
            let plan = planning.await;
            let view = this.clone();
            let _ = this.update_in(cx, |_, window, cx| {
                let name = files::name_of(&rel).to_owned();
                spectrum_ui::confirm(
                    window,
                    cx,
                    tf(Key::DeleteQuestion, &[("name", &name)]),
                    files::delete_message(&plan, bin),
                    t(Key::Delete).into(),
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
                        &UserNotice::new(tf(Key::Deleted, &[("name", &name)]), ""),
                        Tone::Success,
                    );
                    this.show_gallery(window, cx);
                }
                Err(why) => {
                    if let Some(editor) = this.editor_mut() {
                        editor.gone = false;
                    }
                    let notice = UserNotice::new(tf(Key::CouldntDelete, &[("name", &name)]), why);
                    show_notice(window, cx, &notice, Tone::Error);
                }
            });
        })
        .detach();
    }
}

fn current_mermaid(editor: &Editor) -> Option<Arc<Picture>> {
    if editor.gone
        || editor.disk != Disk::InStep
        || editor.session.is_changed()
        || !editor.preview.exportable(&editor.on_disk)
    {
        return None;
    }
    editor.preview.mermaid.clone()
}

fn figure_bytes(picture: &Picture) -> (&'static str, &[u8]) {
    match &picture.pdf {
        Ok(bytes) => ("pdf", bytes),
        Err(_) => ("png", &picture.png),
    }
}

/// Why a Mermaid diagram can't be inserted, or exported (`exporting`), yet.
pub(super) fn render_notice(editor: &Editor, exporting: bool) -> UserNotice {
    let detail = match editor.preview.status {
        PreviewStatus::Compiling => t(Key::WaitMermaid),
        PreviewStatus::Failed => editor
            .preview
            .failure
            .as_deref()
            .unwrap_or(t(Key::MermaidCouldntRender)),
        _ => t(Key::SaveAndWaitMermaid),
    };
    UserNotice::new(
        t(if exporting {
            Key::RenderBeforeExporting
        } else {
            Key::RenderBeforeInserting
        }),
        detail,
    )
}

fn emit_insert(
    rel: String,
    language: DiagramLanguage,
    window: &mut Window,
    cx: &mut Context<ComposerView>,
) {
    cx.emit(ComposerEvent::Insert { rel, language });
    let notice = UserNotice::new(t(Key::FigureReady), "");
    show_notice(window, cx, &notice, Tone::Success);
}

/// Drops the timers and the compile of a diagram that is closing or gone.
fn self_stop(editor: &mut Editor) {
    editor.reparse_task = None;
    editor.commit_task = None;
    editor.refresh_task = None;
    editor.compile_task = None;
}
