#![allow(
    clippy::too_many_lines,
    reason = "GPUI element trees read top to bottom"
)]
//! The Insert (+) menu, the Insert figure and Insert table panel, images pasted or dropped on the
//! editor, and the packages an insert needs (session 2f): the workspace's side of `crate::insert`.

use super::WorkspaceView;
use crate::insert::{FloatsContext, FloatsEvent, FloatsPanel, FloatsTab, InsertRequest};
use gpui_kit::{AppContext, Context, Entity, Focusable, IntoElement, ParentElement, Window, div};
use spectrum_core::UserNotice;
use spectrum_editor::insert::{
    InsertEntry, InsertItem, InsertLayout, add_libraries, add_packages, add_typst_subfigure,
    change_between, insert_entries, loaded_libraries, loaded_packages, preamble_inputs,
    preamble_of,
};
use spectrum_editor::{Edit, EditorView, ImageEvent, Language, Transaction, TypingSettings};
use spectrum_i18n::research::Key as R;
use spectrum_theme::{SpectrumTheme, ToolbarSlot};
use spectrum_ui::menu::{PopupMenuItem, menu_icon};
use spectrum_ui::{IconButton, IconName, SpectrumIcon, Tone, show_notice, tr, tr_fill};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::Write as _;
use std::path::{Path, PathBuf};

fn refs(v: &[String]) -> Vec<&str> {
    v.iter().map(String::as_str).collect()
}

/// What an insert needs in the preamble.
#[derive(Default)]
struct Wanted {
    packages: Vec<String>,
    first: Vec<String>,
    diagrams: Vec<String>,
}

fn slash(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

impl WorkspaceView {
    /// The right-click menu's Jyutping wraps (2.8's `jyutpingWrapNow`): the selection in a
    /// `jyutpingscope` or in `\xjyutping*{…}`, as one undo step, the cursor where 2.8 put it.
    pub(super) fn jyutping_wrap_selection(
        &mut self,
        kind: spectrum_convert::jyutping::WrapKind,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.active() else {
            return;
        };
        let editor = doc.editor.clone();
        editor.update(cx, |editor, cx| {
            let range = editor.selections().primary().range();
            if range.is_empty() {
                return;
            }
            let text = editor.document().read(cx).buffer().text();
            let wrap =
                spectrum_convert::jyutping::jyutping_wrap(&text, range.start, range.end, kind);
            editor.edit(
                spectrum_editor::Transaction::new(vec![spectrum_editor::Edit::new(
                    wrap.from..wrap.to,
                    &wrap.insert,
                )])
                .with_selections(spectrum_editor::SelectionSet::cursor(wrap.cursor))
                .with_kind(spectrum_editor::EditKind::Other),
                cx,
            );
        });
    }

    /// The open document's language, when one is open.
    #[allow(
        clippy::option_option,
        reason = "no file open, or a file of no language"
    )]
    fn insert_language(&self) -> Option<Option<Language>> {
        self.active().map(|d| Language::from_path(&d.rel))
    }

    fn floats_context(&self) -> FloatsContext {
        let main = self
            .main_file
            .clone()
            .or_else(|| self.open_file.clone())
            .unwrap_or_default();
        FloatsContext {
            // a .bib or plain file takes LaTeX's floats, as 2.8's Insert menu did
            language: self.insert_language().map(|l| {
                l.filter(|l| *l != Language::Bibtex)
                    .unwrap_or(Language::Latex)
            }),
            root: self.root.clone(),
            files: self
                .items
                .iter()
                .filter(|i| !i.is_dir())
                .map(|i| slash(&i.rel))
                .collect(),
            main_dir: main.parent().map(slash).unwrap_or_default(),
            typst_version: self.options.typst_version.clone(),
        }
    }

    /// The Insert figure or Insert table tool, over the workspace.
    pub fn open_floats(&mut self, tab: FloatsTab, window: &mut Window, cx: &mut Context<Self>) {
        let context = self.floats_context();
        let panel = if let Some((panel, _)) = &self.floats {
            panel.update(cx, |p, cx| {
                p.set_context(context, cx);
                p.set_tab(tab, cx);
            });
            panel.clone()
        } else {
            let panel = cx.new(|cx| FloatsPanel::new(tab, context, window, cx));
            let subscription = cx.subscribe_in(&panel, window, Self::on_floats_event);
            self.floats = Some((panel.clone(), subscription));
            panel
        };
        self.floats_open = true;
        panel.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    /// The panel, while it is open.
    pub fn floats(&self) -> Option<&Entity<FloatsPanel>> {
        let open = self.floats.as_ref().filter(|_| self.floats_open);
        open.map(|(p, _)| p)
    }

    /// Puts the panel away. It is kept, so a table typed into it is there when Insert is opened again.
    fn close_floats(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.floats_open = false;
        if let Some(editor) = self.editor() {
            editor.focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    fn on_floats_event(
        &mut self,
        _: &Entity<FloatsPanel>,
        event: &FloatsEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            FloatsEvent::Close => self.close_floats(window, cx),
            FloatsEvent::Insert(request) => {
                let request = request.clone();
                self.close_floats(window, cx);
                self.apply_insert(request, window, cx);
            }
        }
    }

    /// An image pasted or dropped on an editor goes to Insert figure.
    pub(super) fn on_image_event(
        &mut self,
        _: &Entity<EditorView>,
        event: &ImageEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_floats(FloatsTab::Figure, window, cx);
        let Some(panel) = self.floats().cloned() else {
            return;
        };
        let event = event.clone();
        panel.update(cx, |p, cx| match event {
            ImageEvent::Pasted(image) => p.add_image(image, window, cx),
            ImageEvent::Files(paths) => p.add_files(paths, window, cx),
        });
    }

    /// Saves the new images (never over a file), puts the text at the cursor, then adds what the
    /// preamble lacks.
    fn apply_insert(
        &mut self,
        request: InsertRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(rel) = self.open_file.clone() else {
            return;
        };
        let root = self.root.clone();
        let save = request.save.clone();
        let saving = cx.background_spawn(async move {
            for (path, bytes) in &save {
                let abs = root.join(path);
                if let Some(dir) = abs.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| (path.clone(), e))?;
                }
                std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&abs)
                    .and_then(|mut f| f.write_all(bytes))
                    .map_err(|e| (path.clone(), e))?;
            }
            Ok::<(), (String, std::io::Error)>(())
        });
        cx.spawn_in(window, async move |this, cx| {
            let saved = saving.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Err((path, error)) = saved {
                    let notice =
                        UserNotice::new(tr(cx, R::InsertFigureFailed), format!("{path}: {error}"));
                    show_notice(window, cx, &notice, Tone::Error);
                    // nothing went in: the panel comes back as it was
                    this.floats_open = this.floats.is_some();
                    cx.notify();
                    return;
                }
                let Some(ix) = this.doc_index(&rel) else {
                    return;
                };
                // it is in: the next Insert starts afresh
                this.floats = None;
                let editor = this.docs[ix].editor.clone();
                if request.typst_subfigure {
                    let text = this.docs[ix].document.read(cx).buffer().text();
                    if let Some(after) = add_typst_subfigure(&text) {
                        let (range, insert) = change_between(&text, &after);
                        editor.update(cx, |e, cx| {
                            e.edit(Transaction::new(vec![Edit::new(range, &insert)]), cx)
                        });
                    }
                }
                editor.update(cx, |e, cx| {
                    e.insert_at_cursor(&request.text, InsertLayout::Float, None, cx);
                });
                editor.focus_handle(cx).focus(window, cx);
                let wanted = Wanted {
                    packages: request.packages.clone(),
                    first: request.first.clone(),
                    diagrams: request.diagrams.clone(),
                };
                this.ensure_packages(wanted, request.done.clone(), window, cx);
                if !request.save.is_empty() {
                    this.refresh(window, cx);
                }
            });
        })
        .detach();
    }

    /// Adds the packages the main file (and the files its preamble `\input`s) doesn't load yet,
    /// then says `done` and what was added.
    fn ensure_packages(
        &mut self,
        wanted: Wanted,
        done: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let latex_target = self
            .insert_language()
            .is_some_and(|l| l.is_none_or(|l| l == Language::Latex || l == Language::Bibtex));
        let main = self
            .main_file
            .clone()
            .filter(|m| Language::from_path(m) == Some(Language::Latex))
            .or_else(|| self.open_file.clone());
        let nothing =
            wanted.packages.is_empty() && wanted.first.is_empty() && wanted.diagrams.is_empty();
        let (Some(main), true, false) = (main, latex_target, nothing) else {
            if !done.is_empty() {
                show_notice(window, cx, &UserNotice::new(done, ""), Tone::Success);
            }
            return;
        };
        // open files as they are in the editor; the rest from disk, off the UI thread
        let open: HashMap<PathBuf, String> = self
            .docs
            .iter()
            .map(|d| (d.rel.clone(), d.document.read(cx).buffer().text()))
            .collect();
        let files: HashSet<PathBuf> = self
            .items
            .iter()
            .filter(|i| !i.is_dir())
            .map(|i| i.rel.clone())
            .collect();
        let root = self.root.clone();
        let read = move |p: &Path| {
            open.get(p)
                .cloned()
                .or_else(|| std::fs::read_to_string(root.join(p)).ok())
        };
        let main_for_task = main.clone();
        let checked = cx.background_spawn(async move {
            let mut read = read;
            let packages = preamble_inputs(&main_for_task, &files, false, &mut read);
            let libraries = preamble_inputs(&main_for_task, &files, true, &mut read);
            // a composer diagram's own packages and TikZ libraries
            let (mut diagram_packages, mut diagram_libraries) = (BTreeSet::new(), BTreeSet::new());
            for diagram in &wanted.diagrams {
                let text = read(Path::new(diagram)).unwrap_or_default();
                let preamble = preamble_of(&text);
                diagram_packages.extend(
                    loaded_packages(preamble)
                        .into_iter()
                        .filter(|p| p != "standalone"),
                );
                diagram_libraries.extend(loaded_libraries(preamble));
            }
            let before = read(&main_for_task).unwrap_or_default();
            (
                packages,
                libraries,
                diagram_packages,
                diagram_libraries,
                wanted,
                before,
            )
        });
        self.package_task = cx.spawn_in(window, async move |this, cx| {
            let (loaded, loaded_libs, diagram_packages, diagram_libraries, wanted, disk_text) =
                checked.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let missing = |names: &mut dyn Iterator<Item = String>,
                               have: &BTreeSet<String>|
                 -> Vec<String> {
                    names.filter(|n| !have.contains(n)).collect()
                };
                let first = missing(&mut wanted.first.into_iter(), &loaded);
                let mut normal = missing(&mut wanted.packages.into_iter(), &loaded);
                normal.extend(missing(&mut diagram_packages.into_iter(), &loaded));
                let libraries = missing(&mut diagram_libraries.into_iter(), &loaded_libs);
                let open_ix = this.doc_index(&main);
                let before = open_ix.map_or(disk_text, |ix| {
                    this.docs[ix].document.read(cx).buffer().text()
                });
                let early = add_packages(&before, &refs(&first), true);
                let packed = add_packages(&early.source, &refs(&normal), false);
                let libbed = add_libraries(&packed.source, &refs(&libraries));
                let mut lines: Vec<String> = early
                    .added
                    .iter()
                    .chain(&packed.added)
                    .map(|p| format!("\\usepackage{{{p}}}"))
                    .collect();
                if !libbed.added.is_empty() {
                    lines.push(format!("\\usetikzlibrary{{{}}}", libbed.added.join(",")));
                }
                let name = slash(&main);
                if early.no_document || packed.no_document || libbed.no_document {
                    let needed: Vec<String> = first
                        .iter()
                        .chain(&normal)
                        .map(|p| format!("\\usepackage{{{p}}}"))
                        .collect();
                    let detail = tr_fill(
                        cx,
                        R::InsertNoBeginDocument,
                        &[
                            ("name", &name),
                            ("begin", &"\\begin{document}"),
                            ("packages", &needed.join(", ")),
                        ],
                    );
                    let notice = UserNotice::new(done, detail);
                    show_notice(window, cx, &notice, Tone::Error);
                    return;
                }
                if lines.is_empty() {
                    show_notice(window, cx, &UserNotice::new(done, ""), Tone::Success);
                    return;
                }
                let after = libbed.source;
                let detail = tr_fill(
                    cx,
                    R::InsertAddedPackages,
                    &[("packages", &lines.join(", ")), ("name", &name)],
                );
                let notice = UserNotice::new(done, detail);
                // in the editor as one change, so one undo takes it back
                let Some(ix) = open_ix else {
                    // not open: said once the file has them, or why it hasn't
                    let abs = this.root.join(&main);
                    let write = cx.background_spawn(async move {
                        spectrum_core::write_atomic(&abs, after.as_bytes())
                    });
                    cx.spawn_in(window, async move |_, cx| {
                        let written = write.await;
                        let _ = cx.update(|window, cx| match written {
                            Ok(()) => show_notice(window, cx, &notice, Tone::Success),
                            Err(err) => show_notice(window, cx, &err.notice(), Tone::Error),
                        });
                    })
                    .detach();
                    return;
                };
                let (range, insert) = change_between(&before, &after);
                this.docs[ix].editor.update(cx, |e, cx| {
                    e.edit(Transaction::new(vec![Edit::new(range, &insert)]), cx)
                });
                show_notice(window, cx, &notice, Tone::Success);
            });
        });
    }

    /// One of the Insert menu's own entries, at the cursor, its placeholder selected.
    fn insert_item(&mut self, item: &InsertItem, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else {
            return;
        };
        let layout = if item.block {
            InsertLayout::Block
        } else {
            InsertLayout::Inline
        };
        editor.update(cx, |e, cx| {
            e.insert_at_cursor(item.text, layout, Some(item.select), cx);
        });
        editor.focus_handle(cx).focus(window, cx);
        let wanted = Wanted {
            packages: item.packages.iter().map(|p| (*p).to_owned()).collect(),
            ..Wanted::default()
        };
        self.ensure_packages(wanted, String::new(), window, cx);
    }

    /// The pastel `+` button and its menu: the entries for the open file's language, then the
    /// user's own snippets for it.
    pub(super) fn insert_button(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let language = self.insert_language();
        let entity = cx.entity().downgrade();
        let insert = tr(cx, R::InsertMenu);
        let button = IconButton::pastel("Insert", SpectrumIcon::Insert, ToolbarSlot::Insert, theme)
            .tooltip(insert);
        spectrum_ui::icon_menu_button(
            "insert-menu",
            insert,
            div().child(button),
            move |mut menu, _, cx| {
                let Some(language) = language else {
                    return menu
                        .item(PopupMenuItem::new(tr(cx, R::InsertMenuNeedsFile)).disabled(true));
                };
                for entry in insert_entries(language) {
                    let entity = entity.clone();
                    menu = match entry {
                        InsertEntry::Separator => menu.separator(),
                        InsertEntry::Item(item) => menu.item(
                            PopupMenuItem::new(tr(cx, item.label))
                                .icon(menu_icon(item.icon))
                                .on_click(move |_, window, cx| {
                                    let _ = entity
                                        .update(cx, |this, cx| this.insert_item(item, window, cx));
                                }),
                        ),
                        InsertEntry::Figure | InsertEntry::Table => {
                            let (label, glyph, tab) = if entry == InsertEntry::Figure {
                                (R::InsertMenuFigure, SpectrumIcon::Figure, FloatsTab::Figure)
                            } else {
                                (R::InsertMenuTable, SpectrumIcon::Table, FloatsTab::Table)
                            };
                            let label = tr(cx, label);
                            menu.item(PopupMenuItem::new(label).icon(menu_icon(glyph)).on_click(
                                move |_, window, cx| {
                                    let _ = entity
                                        .update(cx, |this, cx| this.open_floats(tab, window, cx));
                                },
                            ))
                        }
                        InsertEntry::Diagram => {
                            let menu = menu.item(
                                PopupMenuItem::new(tr(cx, R::InsertMenuDiagram))
                                    .icon(menu_icon(SpectrumIcon::Diagram))
                                    .on_click(|_, window, cx| {
                                        window.dispatch_action(
                                            Box::new(crate::actions::DrawDiagram),
                                            cx,
                                        );
                                    }),
                            );
                            if language.is_none_or(|l| l == Language::Latex) {
                                menu.item(
                                    PopupMenuItem::new(tr(cx, R::InsertMenuJyutping))
                                        .icon(menu_icon(SpectrumIcon::Jyutping))
                                        .on_click(move |_, window, cx| {
                                            let _ = entity.update(cx, |this, cx| {
                                                this.open_jyutping(window, cx);
                                            });
                                        }),
                                )
                            } else {
                                menu
                            }
                        }
                    };
                }
                // the user's own snippets for this kind of file
                let own: Vec<_> = TypingSettings::get(cx)
                    .snippets
                    .iter()
                    .filter(|s| {
                        language.is_some_and(|l| s.kinds.contains(&l))
                            || (language.is_none() && s.kinds.contains(&Language::Latex))
                    })
                    .cloned()
                    .collect();
                if !own.is_empty() {
                    menu = menu.separator();
                }
                for snippet in own {
                    let entity = entity.clone();
                    menu = menu.item(
                        PopupMenuItem::new(snippet.name.clone())
                            .icon(menu_icon(IconName::Braces))
                            .on_click(move |_, window, cx| {
                                let _ = entity.update(cx, |this, cx| {
                                    if let Some(editor) = this.editor() {
                                        editor.update(cx, |e, cx| {
                                            let range = e.selections().primary().range();
                                            e.insert_snippet(&snippet, range, cx);
                                        });
                                        editor.focus_handle(cx).focus(window, cx);
                                    }
                                });
                            }),
                    );
                }
                menu
            },
        )
    }
}

#[cfg(all(test, unix))]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]
    use super::*;
    use crate::workspace::tests::open;
    use gpui_kit::TestAppContext;
    use std::os::unix::fs::PermissionsExt as _;

    /// panels-16: what was typed into Insert is there when it is opened again, until something is inserted.
    #[gpui_kit::test]
    fn insert_keeps_what_was_typed_until_it_is_inserted(cx: &mut TestAppContext) {
        let mut t = open(&[("one.tex", "text\n")], cx);
        let reopened = |t: &mut crate::workspace::tests::Loop| {
            t.update(|w, window, cx| {
                w.open_floats(FloatsTab::Table, window, cx);
                w.floats().cloned().unwrap()
            })
        };
        let first = reopened(&mut t);
        // Escape, the close button or a click outside
        t.cx.update(|_, cx| first.update(cx, |_, cx| cx.emit(FloatsEvent::Close)));
        t.cx.run_until_parked();
        assert!(t.update(|w, _, _| w.floats().is_none()), "closed");
        assert_eq!(reopened(&mut t), first, "a new, empty panel");
        // Insert whose picture can't be saved (a file of that name is there)
        let insert = |t: &mut crate::workspace::tests::Loop, save: &str| {
            let request = InsertRequest {
                text: "\\begin{table}\\end{table}".to_owned(),
                save: vec![(save.to_owned(), vec![1].into())],
                ..InsertRequest::default()
            };
            t.cx.update(|_, cx| first.update(cx, |_, cx| cx.emit(FloatsEvent::Insert(request))));
            t.cx.run_until_parked();
        };
        insert(&mut t, "one.tex");
        assert_eq!(
            t.update(|w, _, _| w.floats().cloned()),
            Some(first.clone()),
            "gone with its captions though nothing was inserted"
        );
        insert(&mut t, "new.png");
        assert!(t.text("one.tex").contains("begin{table}"), "inserted");
        assert!(
            t.update(|w, _, _| w.floats().is_none()),
            "closed once it is in"
        );
        assert_ne!(reopened(&mut t), first, "the next one starts afresh");
    }

    /// panels-17: the main file isn't open and can't be written.
    #[gpui_kit::test]
    fn packages_that_could_not_be_added_are_not_said_to_be(cx: &mut TestAppContext) {
        let main = "\\documentclass{article}\n\\begin{document}\n\\input{one}\n\\end{document}\n";
        let mut t = open(&[("one.tex", "text\n"), ("thesis/main.tex", main)], cx);
        t.update(|w, window, cx| {
            w.close_tab(Path::new("thesis/main.tex"), window, cx);
            w.main_file = Some("thesis/main.tex".into());
            w.open(Path::new("one.tex"), window, cx);
        });
        t.cx.run_until_parked();
        let folder = t.root.join("thesis");
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
        t.update(|w, window, cx| {
            let wanted = Wanted {
                packages: vec!["booktabs".to_owned()],
                ..Wanted::default()
            };
            w.ensure_packages(wanted, "Inserted".to_owned(), window, cx);
        });
        t.cx.run_until_parked();
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(t.disk("thesis/main.tex"), main, "the write failed");
        let tone = t.cx.read(|cx| cx.global::<spectrum_ui::LastNotice>().1);
        assert_eq!(tone, Tone::Error, "it said the packages were added");
    }
}
