//! The PDF pane's extras (session 4c): the project's layout and each document's page kept between
//! launches (`<cache>/view.json`, this computer's), the PDF following the open file, the page
//! bar's document switcher, Download, Typst Live (Tinymist lays the document out as it is typed)
//! and the Markdown preview. What the pane's bar gains is drawn through `PdfPanel::set_accessory`.

use super::compile::slashed;
use super::md_preview::{MarkdownPreview, MarkdownPreviewEvent};
use super::{ViewMode, WorkspaceView};
use crate::runtime::spawn_tokio;
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Entity, InteractiveElement, IntoElement,
    ParentElement, StatefulInteractiveElement, Styled, Subscription, Task, WeakEntity, Window, div,
    prelude::*, px, svg,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use spectrum_lsp::ServerKind;
use spectrum_lsp::lsp_types::{ExecuteCommandParams, request::ExecuteCommand};
use spectrum_pdf::{PdfPanelEvent, SidebarTab, Zoom};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::i18n::pdf::Key as T;
use spectrum_ui::menu::PopupMenuItem;
use spectrum_ui::{IconLabel as _, KeyButton as _, PillButton};
use spectrum_ui::{Tone, menu_button, show_notice};
use spectrum_ui::{tr, tr_fill};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Pages remembered, newest kept (2.8's 200).
const KEPT_PAGES: usize = 200;

/// The layout 2.8 kept between launches (`DEFAULT_LAYOUT`), here per project, with two-page view.
// 2.8's saved fields, each a switch of its own
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Layout {
    sidebar_collapsed: bool,
    /// "editor", "split" or "pdf".
    view: String,
    outline_open: bool,
    /// "width", "fit" or a scale.
    pdf_zoom: Value,
    pdf_sidebar_open: bool,
    /// "contents" or "pages".
    pdf_sidebar_tab: String,
    two_page: bool,
    /// The editor's share of the editor | PDF split.
    split: f32,
}

/// 2.8's `DEFAULT_LAYOUT.split`.
const SPLIT: f32 = 0.46;

impl Default for Layout {
    fn default() -> Self {
        Self {
            sidebar_collapsed: false,
            view: "split".into(),
            outline_open: true,
            pdf_zoom: "width".into(),
            pdf_sidebar_open: false,
            pdf_sidebar_tab: "contents".into(),
            two_page: false,
            split: SPLIT,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Memory {
    layout: Layout,
    /// Each document's page (0-based), by its project path; the order they were last read in.
    pages: BTreeMap<String, usize>,
    /// The documents by the order they were last read in (oldest first), to keep the newest.
    order: Vec<String>,
}

fn zoom_value(zoom: Zoom) -> Value {
    match zoom {
        Zoom::FitWidth => "width".into(),
        Zoom::FitPage => "fit".into(),
        Zoom::Scale(s) => Value::from((f64::from(s) * 100.).round() / 100.),
    }
}

/// The editor's share of the split, kept between a tenth and nine tenths.
fn share(editor: f32, pdf: f32) -> Option<f32> {
    let total = editor + pdf;
    (total > 0.).then(|| (editor / total).clamp(0.1, 0.9))
}

fn zoom_of(value: &Value) -> Zoom {
    match value {
        Value::String(s) if s == "fit" => Zoom::FitPage,
        #[allow(clippy::cast_possible_truncation)]
        Value::Number(n) => n.as_f64().map_or(Zoom::FitWidth, |s| {
            Zoom::Scale((s as f32).clamp(
                spectrum_pdf::layout::MIN_ZOOM,
                spectrum_pdf::layout::MAX_ZOOM,
            ))
        }),
        _ => Zoom::FitWidth,
    }
}

/// Typst Live: Tinymist's PDF of the document as it is typed, in the PDF's place.
pub(super) struct Live {
    doc: PathBuf,
    /// Why it can't show (then the bar says so, with Back to the PDF).
    why: Option<String>,
    export: Task<()>,
}

#[derive(Default)]
pub(super) struct PdfExtras {
    /// The project's documents (a `.tex` with `\documentclass`, `.typ`, `.md`), read with the tree.
    pub(super) docs: Vec<PathBuf>,
    docs_task: Option<Task<()>>,
    memory: Memory,
    /// The memory has been read (nothing is written before, so a launch never loses it).
    memory_read: bool,
    saved: Option<Memory>,
    save_task: Option<Task<()>>,
    follow_task: Option<Task<()>>,
    /// The Outline's headings shown in the PDF's Contents, by their index there.
    headings: Vec<usize>,
    preview: Option<(Entity<MarkdownPreview>, Subscription)>,
    live: Option<Live>,
    accessory_set: bool,
    /// A kept split to put back once the panes have their width.
    pending_split: Option<f32>,
}

/// The PDF a document's compile left: beside it, else in its build folder. Blocking.
fn pdf_of(root: &Path, cache: &Path, doc: &Path) -> Option<PathBuf> {
    let beside = root.join(doc).with_extension("pdf");
    if beside.is_file() {
        return Some(beside);
    }
    std::fs::read_dir(cache.join("build").join(doc))
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")))
        .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
}

/// `% !TEX root = …` in the first 4 kB, as a project path from the file's folder.
fn tex_root(rel: &Path, text: &str) -> Option<PathBuf> {
    let head = text.get(..text.len().min(4096)).unwrap_or(text);
    let name = head.lines().find_map(|l| {
        let l = l.trim_start().strip_prefix('%')?.trim_start();
        let rest = l.strip_prefix("!TEX")?.trim_start();
        let rest = rest
            .strip_prefix("root")
            .or_else(|| rest.strip_prefix("ROOT"))?;
        Some(
            rest.trim_start()
                .strip_prefix('=')?
                .trim()
                .replace('\\', "/"),
        )
    })?;
    let mut parts: Vec<String> = rel
        .parent()
        .map(|p| {
            p.components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    for part in name.split('/') {
        match part {
            ".." => {
                parts.pop()?;
            }
            "" | "." => {}
            p => parts.push(p.to_owned()),
        }
    }
    Some(parts.iter().collect())
}

/// A `\documentclass{subfiles}` or `{standalone}`: part of its document, not one of its own.
fn part_of_main(text: &str) -> bool {
    text.lines().take(200).any(|l| {
        let code = l.split('%').next().unwrap_or("");
        code.contains("\\documentclass")
            && (code.contains("{subfiles}") || code.contains("{standalone}"))
    })
}

/// A free name in `dir` as Finder gives one: "Thesis v1.2.pdf", then "Thesis v1.2 2.pdf".
fn download_path(dir: &Path, name: &str) -> PathBuf {
    let named = Path::new(name);
    let stem = named.file_stem().unwrap_or_default().to_string_lossy();
    let ext = named
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let mut path = dir.join(name);
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{stem} {n}{ext}"));
        n += 1;
    }
    path
}

/// A download's name: the main document's under the project's name, another under its own.
fn download_stem(project: &str, doc: Option<&Path>, main: Option<&Path>) -> String {
    let own = doc
        .filter(|d| Some(*d) != main)
        .and_then(|d| d.file_stem())
        .map(|s| s.to_string_lossy().into_owned());
    let name = own.unwrap_or_else(|| project.to_owned());
    let clean: String = name
        .chars()
        .filter(|c| !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();
    let clean = clean.trim().to_owned();
    if clean.is_empty() {
        "document".into()
    } else {
        clean
    }
}

fn downloads_dir() -> Option<PathBuf> {
    directories::UserDirs::new().and_then(|u| {
        u.download_dir()
            .map(Path::to_path_buf)
            .or_else(|| Some(u.home_dir().join("Downloads")))
    })
}

/// Tinymist's answer to `tinymist.exportPdf`: the PDF it wrote.
fn exported_path(answer: &Value) -> Option<PathBuf> {
    match answer {
        Value::String(s) => Some(PathBuf::from(s)),
        Value::Object(o) => o.get("path").and_then(Value::as_str).map(PathBuf::from),
        _ => None,
    }
}

/// Whether Tinymist was downloaded (the toolchain is found off the UI thread).
fn toolchain_has_tinymist() -> bool {
    crate::workspace::engines_dir().is_some_and(|d| d.join("tinymist").is_dir())
}

fn extension_is(rel: &Path, exts: &[&str]) -> bool {
    rel.extension()
        .is_some_and(|e| exts.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

impl WorkspaceView {
    /// Reads the project's view memory and applies it (on open).
    pub(super) fn read_view_memory(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let file = self.cache_dir.join("view.json");
        cx.spawn_in(window, async move |this, cx| {
            let memory: Memory = cx
                .background_executor()
                .spawn(async move {
                    std::fs::read(&file)
                        .ok()
                        .and_then(|b| serde_json::from_slice(&b).ok())
                        .unwrap_or_default()
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| this.apply_memory(memory, window, cx));
        })
        .detach();
        self.install_pdf_accessory(cx);
    }

    fn apply_memory(&mut self, memory: Memory, window: &mut Window, cx: &mut Context<Self>) {
        let l = &memory.layout;
        self.sidebar_open = !l.sidebar_collapsed;
        self.outline_open = l.outline_open;
        let view = match l.view.as_str() {
            "editor" => ViewMode::Editor,
            "pdf" => ViewMode::Pdf,
            _ => ViewMode::Split,
        };
        self.set_view_mode(view, window, cx);
        self.extras.pending_split = Some(l.split);
        let (zoom, spread) = (zoom_of(&l.pdf_zoom), l.two_page);
        let tab = match l.pdf_sidebar_tab.as_str() {
            "pages" => SidebarTab::Pages,
            "notes" => SidebarTab::Notes,
            _ => SidebarTab::Contents,
        };
        let open = l.pdf_sidebar_open;
        let page = self
            .pdf_doc
            .as_ref()
            .or(self.main_file.as_ref())
            .and_then(|d| memory.pages.get(&slashed(d)).copied());
        self.pdf.update(cx, |pdf, cx| {
            pdf.set_zoom(zoom, cx);
            pdf.set_spread(spread, cx);
            pdf.set_sidebar(open, tab, cx);
            if let Some(page) = page {
                pdf.go_to_page(page, cx);
            }
        });
        self.extras.memory = memory;
        self.extras.memory_read = true;
        self.extras.saved = Some(self.extras.memory.clone());
        cx.notify();
    }

    /// Puts a kept split back once the editor and the PDF both show and have been laid out.
    pub(super) fn restore_split(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(split) = self.extras.pending_split else {
            return;
        };
        if self.view != ViewMode::Split {
            return;
        }
        let width = f32::from(self.split.read(cx).container_size());
        if width <= 0. {
            return;
        }
        self.extras.pending_split = None;
        let state = self.split.clone();
        window.defer(cx, move |window, cx| {
            state.update(cx, |s, cx| {
                s.resize_panel(0, gpui_kit::px(width * split.clamp(0.1, 0.9)), window, cx);
            });
        });
    }

    /// Keeps the layout as it is now; written a moment after it last changed.
    pub(super) fn remember_view(&mut self, cx: &mut Context<Self>) {
        if !self.extras.memory_read {
            return;
        }
        let pdf = self.pdf.read(cx);
        let (open, tab) = pdf.sidebar();
        // the split as dragged, while both sides show and a kept one isn't waiting to go back
        let sizes = self.split.read(cx).sizes();
        let split = match (self.view, sizes.as_slice()) {
            (ViewMode::Split, [editor, pdf]) if self.extras.pending_split.is_none() => {
                share(f32::from(*editor), f32::from(*pdf))
            }
            _ => None,
        }
        .unwrap_or(self.extras.memory.layout.split);
        self.extras.memory.layout = Layout {
            sidebar_collapsed: !self.sidebar_open,
            view: match self.view {
                ViewMode::Editor => "editor",
                ViewMode::Split => "split",
                ViewMode::Pdf => "pdf",
            }
            .into(),
            outline_open: self.outline_open,
            pdf_zoom: zoom_value(pdf.zoom()),
            pdf_sidebar_open: open,
            pdf_sidebar_tab: match tab {
                SidebarTab::Pages => "pages",
                SidebarTab::Notes => "notes",
                SidebarTab::Contents => "contents",
            }
            .into(),
            two_page: pdf.spread(),
            split,
        };
        if self.extras.saved.as_ref() == Some(&self.extras.memory) {
            return;
        }
        self.extras.saved = Some(self.extras.memory.clone());
        let (file, memory) = (self.cache_dir.join("view.json"), self.extras.memory.clone());
        self.extras.save_task = Some(cx.spawn(async move |_, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(500))
                .await;
            cx.background_executor()
                .spawn(async move {
                    let written = serde_json::to_vec_pretty(&memory)
                        .map_err(|e| e.to_string())
                        .and_then(|bytes| {
                            if let Some(dir) = file.parent() {
                                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                            }
                            spectrum_core::write_atomic(&file, &bytes).map_err(|e| e.to_string())
                        });
                    if let Err(err) = written {
                        tracing::warn!(%err, "can't keep the PDF pane's layout");
                    }
                })
                .await;
        }));
    }

    /// What the PDF pane says that the workspace answers.
    pub(super) fn on_pdf_event(
        &mut self,
        event: &PdfPanelEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            PdfPanelEvent::PageChanged { page, .. } => {
                // Live's own PDF isn't a document's
                if self.extras.live.is_none()
                    && let Some(doc) = self.pdf_doc.as_ref().map(|d| slashed(d))
                {
                    let memory = &mut self.extras.memory;
                    memory.pages.insert(doc.clone(), *page);
                    memory.order.retain(|d| d != &doc);
                    memory.order.push(doc);
                    while memory.order.len() > KEPT_PAGES {
                        let old = memory.order.remove(0);
                        memory.pages.remove(&old);
                    }
                }
                self.remember_view(cx);
            }
            PdfPanelEvent::SourceHeading(ix) => {
                if let Some(item) = self
                    .extras
                    .headings
                    .get(*ix)
                    .and_then(|i| self.outline.get(*i))
                {
                    let (file, line) = (item.file.clone(), item.line);
                    if let Some(file) = file.or_else(|| self.open_file.clone()) {
                        self.jump_to(&file, super::Jump::Line(line), window, cx);
                    }
                }
            }
            PdfPanelEvent::DocumentLink => self.open_linked_document(window, cx),
            PdfPanelEvent::ZoomChanged(_) | PdfPanelEvent::LayoutChanged => self.remember_view(cx),
            PdfPanelEvent::SendToAgent { page, x, y } => {
                self.page_to_agent(*page, *x, *y, window, cx);
            }
            PdfPanelEvent::SendNotesToAgent(notes) => {
                self.notes_to_agent(notes.clone(), window, cx);
            }
            other => self.on_pdf_todo_event(other, window, cx),
        }
    }

    /// A link into another document: its PDF shows (the first `\externaldocument` the document
    /// names; PDFium doesn't say which file a link goes to).
    fn open_linked_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.pdf_doc.clone() else {
            return;
        };
        let (root, docs) = (self.root.clone(), self.extras.docs.clone());
        cx.spawn_in(window, async move |this, cx| {
            let linked = cx
                .background_executor()
                .spawn(async move {
                    let tex = std::fs::read_to_string(root.join(&doc)).ok()?;
                    let dir = doc.parent().map(Path::to_path_buf).unwrap_or_default();
                    spectrum_compile::external_documents(&tex)
                        .into_iter()
                        .map(|name| {
                            let rel = dir.join(&name);
                            if rel.extension().is_none() {
                                rel.with_extension("tex")
                            } else {
                                rel
                            }
                        })
                        .find(|rel| docs.contains(rel))
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Some(rel) = linked {
                    this.show_pdf_of(rel, window, cx);
                } else {
                    let notice = spectrum_core::UserNotice::new(
                        tr(cx, T::LinkElsewhere),
                        tr(cx, T::LinkElsewhereDetail),
                    );
                    show_notice(window, cx, &notice, Tone::Info);
                }
            });
        })
        .detach();
    }

    /// Reads the project's documents off the UI thread (with each new tree).
    pub(super) fn read_documents(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let files: Vec<PathBuf> = self
            .items
            .iter()
            .filter(|i| !i.is_dir())
            .map(|i| i.rel.clone())
            .collect();
        self.extras.docs_task = Some(cx.spawn_in(window, async move |this, cx| {
            let docs = cx
                .background_executor()
                .spawn(async move { super::compile_settings::documents(&root, &files) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                let first = this.extras.docs.is_empty();
                this.extras.docs = docs;
                // the file opened with the project follows once the documents are known
                if first {
                    this.follow_open_file(window, cx);
                }
                cx.notify();
            });
        }));
    }

    /// PDF follows the open file (setting): another document's source, or a chapter whose
    /// `% !TEX root` names one, shows that document's PDF; any other file leaves it.
    pub(super) fn follow_open_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.settings.pdf_follows_file {
            return;
        }
        let Some(rel) = self.open_file.clone() else {
            return;
        };
        let Some(text) = self.active().map(|d| {
            let buffer = d.document.read(cx).buffer();
            buffer.slice(0..buffer.len().min(16_384)).to_string()
        }) else {
            return;
        };
        let docs = &self.extras.docs;
        let own = docs.contains(&rel) && !part_of_main(&text);
        let doc = if own {
            Some(rel.clone())
        } else {
            tex_root(&rel, &text).filter(|r| docs.contains(r))
        };
        if let Some(doc) = doc
            && self.pdf_doc.as_ref() != Some(&doc)
        {
            self.show_pdf_of(doc, window, cx);
        }
        // the Markdown preview goes with its document
        if self
            .extras
            .preview
            .as_ref()
            .is_some_and(|(p, _)| p.read(cx).doc() != rel)
        {
            self.extras.preview = None;
        }
    }

    /// Shows a document's PDF at the page it was left at (an empty pane when it has none yet).
    pub fn show_pdf_of(&mut self, doc: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.extras.live = None;
        let (root, cache) = (self.root.clone(), self.cache_dir.clone());
        let page = self
            .extras
            .memory
            .pages
            .get(&slashed(&doc))
            .copied()
            .unwrap_or(0);
        self.pdf_doc = Some(doc.clone());
        self.extras.follow_task = Some(cx.spawn_in(window, async move |this, cx| {
            let pdf = cx
                .background_executor()
                .spawn(async move { pdf_of(&root, &cache, &doc) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.pdf.update(cx, |panel, cx| match pdf {
                    Some(pdf) => panel.open_at(pdf, Some(page), cx),
                    None => panel.close(cx),
                });
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Copies the PDF showing into Downloads under a free name and shows it in the Finder or
    /// Explorer.
    pub fn download_pdf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(from) = self.pdf.read(cx).path().map(Path::to_path_buf) else {
            return;
        };
        let stem = download_stem(
            &self.name,
            self.pdf_doc.as_deref(),
            self.main_file.as_deref(),
        );
        let (no_folder, not_copied) = (tr(cx, T::NoDownloadsFolder), tr(cx, T::CopyFailed));
        cx.spawn_in(window, async move |_, cx| {
            let copied = cx
                .background_executor()
                .spawn(async move {
                    let dir = downloads_dir().ok_or(no_folder)?;
                    let to = download_path(&dir, &format!("{stem}.pdf"));
                    std::fs::copy(&from, &to).map_err(|_| not_copied)?;
                    Ok::<_, &str>(to)
                })
                .await;
            let _ = cx.update(|window, cx| match copied {
                Ok(to) => cx.reveal_path(&to),
                Err(why) => {
                    let notice = spectrum_core::UserNotice::new(tr(cx, T::DownloadFailed), why);
                    show_notice(window, cx, &notice, Tone::Error);
                }
            });
        })
        .detach();
    }

    /// Live is on, and why it can't show when it can't.
    pub fn live_shown(&self) -> Option<Option<&str>> {
        self.extras.live.as_ref().map(|l| l.why.as_deref())
    }

    /// The Markdown preview is in the PDF's place.
    pub fn preview_shown(&self) -> bool {
        self.extras.preview.is_some()
    }

    /// The Typst the Markdown preview draws its formulas with, in place of the built-in one (a
    /// checkout without the bundled engines, as the snapshots run).
    pub fn set_preview_typst(&mut self, typst: std::path::PathBuf, cx: &mut Context<Self>) {
        if let Some((preview, _)) = &self.extras.preview {
            preview.update(cx, |p, cx| {
                p.set_typst(typst);
                cx.notify();
            });
        }
    }

    /// Live on or off for the Typst document whose PDF shows.
    pub fn toggle_live(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.extras.live.take().is_some() {
            self.back_to_pdf(window, cx);
            return;
        }
        let Some(doc) = self.pdf_doc.clone().filter(|d| extension_is(d, &["typ"])) else {
            return;
        };
        let why = if self.server(ServerKind::Tinymist).is_none() {
            Some(
                tr(
                    cx,
                    if toolchain_has_tinymist() {
                        T::LiveStarting
                    } else {
                        T::LiveNeedsTinymist
                    },
                )
                .to_owned(),
            )
        } else {
            None
        };
        self.extras.live = Some(Live {
            doc,
            why,
            export: Task::ready(()),
        });
        self.export_live(Duration::ZERO, cx);
        cx.notify();
    }

    /// The PDF of the document showing again, in place of Live.
    pub fn back_to_pdf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.extras.live = None;
        if let Some(doc) = self.pdf_doc.clone() {
            self.show_pdf_of(doc, window, cx);
        }
    }

    /// An open file changed: Live lays its document out again a moment later.
    pub(super) fn live_edited(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.extras.live.is_some() && extension_is(&self.docs[ix].rel, &["typ"]) {
            self.export_live(Duration::from_millis(300), cx);
        }
    }

    fn export_live(&mut self, pause: Duration, cx: &mut Context<Self>) {
        let Some(server) = self.server(ServerKind::Tinymist).cloned() else {
            return;
        };
        let Some(live) = &mut self.extras.live else {
            return;
        };
        let path = self.root.join(&live.doc);
        live.export = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(pause).await;
            let params = ExecuteCommandParams {
                command: "tinymist.exportPdf".into(),
                arguments: vec![Value::from(path.to_string_lossy().into_owned())],
                work_done_progress_params: spectrum_lsp::lsp_types::WorkDoneProgressParams::default(
                ),
            };
            let answer =
                spawn_tokio(async move { server.request::<ExecuteCommand>(params).await }).await;
            let _ = this.update(cx, |this, cx| {
                let Some(live) = &mut this.extras.live else {
                    return;
                };
                match answer {
                    Ok(Ok(Some(answer))) if exported_path(&answer).is_some() => {
                        live.why = None;
                        if let Some(pdf) = exported_path(&answer) {
                            this.pdf.update(cx, |panel, cx| panel.open(pdf, cx));
                        }
                    }
                    Ok(Ok(_)) => {
                        live.why = Some(tr(cx, T::LiveLayoutFailed).into());
                    }
                    Ok(Err(err)) => {
                        live.why = Some(tr_fill(cx, T::LiveLayoutError, &[("error", &err)]));
                    }
                    Err(err) => live.why = Some(err.to_string()),
                }
                cx.notify();
            });
        });
    }

    /// The Markdown preview on or off for the open Markdown file.
    pub fn toggle_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.extras.preview.take().is_some() {
            cx.notify();
            return;
        }
        let Some((rel, editor)) = self
            .active()
            .filter(|d| extension_is(&d.rel, &["md", "markdown"]))
            .map(|d| (d.rel.clone(), d.editor.clone()))
        else {
            return;
        };
        if self.view == ViewMode::Editor {
            self.set_view_mode(ViewMode::Split, window, cx);
        }
        let root = self.root.clone();
        let preview = cx.new(|cx| MarkdownPreview::new(root, rel.clone(), &editor, None, cx));
        let sub = cx.subscribe_in(&preview, window, move |this, _, event, window, cx| {
            let MarkdownPreviewEvent::GoToLine(line) = event;
            this.jump_to(&rel, super::Jump::Line(line.saturating_sub(1)), window, cx);
        });
        // display maths is drawn by the bundled Typst, as the Assistant's
        let toolchain = super::compile::toolchain(cx);
        let weak = preview.downgrade();
        cx.spawn(async move |_, cx| {
            if let Some(typst) = toolchain.await.and_then(|t| t.engines.typst(None)) {
                let _ = weak.update(cx, |p, cx| {
                    p.set_typst(typst);
                    cx.notify();
                });
            }
        })
        .detach();
        self.extras.preview = Some((preview, sub));
        cx.notify();
    }

    /// The preview in the PDF's place, while on.
    pub(super) fn preview_body(&self) -> Option<AnyElement> {
        self.extras
            .preview
            .as_ref()
            .map(|(p, _)| p.clone().into_any_element())
    }

    /// The bar over the PDF pane while Live or the Markdown preview is on: what shows, or why it
    /// can't (wrapped, never cut), and the way back to the PDF.
    pub(super) fn live_bar(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let name = |p: &Path| {
            p.file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        };
        let (text, why, back) = if let Some(live) = &self.extras.live {
            let text = live
                .why
                .clone()
                .unwrap_or_else(|| tr_fill(cx, T::LiveShowing, &[("doc", &name(&live.doc))]));
            (text, live.why.is_some(), tr(cx, T::BackToPdf))
        } else {
            let (preview, _) = self.extras.preview.as_ref()?;
            let doc = name(preview.read(cx).doc());
            (
                tr_fill(cx, T::MarkdownPreviewing, &[("doc", &doc)]),
                false,
                tr(cx, T::ShowPdf),
            )
        };
        let hover = theme.bg_hover;
        Some(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.))
                .px(px(12.))
                .py(px(6.))
                .min_h(px(40.))
                .border_b_1()
                .border_color(theme.border)
                .text_size(px(12.))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(120.))
                        .text_color(if why {
                            theme.text
                        } else {
                            theme.text_secondary
                        })
                        .child(text),
                )
                .child(
                    div()
                        .id("back-to-pdf")
                        .flex_none()
                        .h(px(22.))
                        .px(px(9.))
                        .flex()
                        .items_center()
                        .rounded_full()
                        .border_1()
                        .border_color(theme.border)
                        .text_color(theme.text)
                        .hover(move |s| s.bg(hover))
                        .cursor_pointer()
                        .child(back)
                        .on_click(cx.listener(|this, _, window, cx| {
                            if this.extras.preview.take().is_some() {
                                cx.notify();
                            } else {
                                this.back_to_pdf(window, cx);
                            }
                        })),
                )
                .into_any_element(),
        )
    }

    /// Keeps the PDF's Contents in step with the Outline (for a PDF without bookmarks).
    pub(super) fn sync_source_contents(&mut self, cx: &mut Context<Self>) {
        let headings: Vec<usize> = self
            .outline
            .iter()
            .enumerate()
            .filter(|(_, i)| i.kind == spectrum_editor::OutlineKind::Heading)
            .map(|(ix, _)| ix)
            .collect();
        let list: Vec<(String, usize)> = headings
            .iter()
            .map(|&ix| {
                (
                    self.outline[ix].title.clone(),
                    usize::from(self.outline[ix].level),
                )
            })
            .collect();
        self.extras.headings = headings;
        self.pdf
            .update(cx, |pdf, cx| pdf.set_source_contents(list, cx));
    }

    /// Download, Live (Typst), the eye (Markdown) and the document switcher, in the PDF's bar.
    fn install_pdf_accessory(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.extras.accessory_set, true) {
            return;
        }
        let weak = cx.entity().downgrade();
        let this = weak.clone();
        self.pdf.update(cx, |pdf, cx| {
            pdf.set_accessory(
                std::rc::Rc::new(move |shown, _window, cx| accessory(&weak, shown, cx)),
                cx,
            );
            pdf.set_empty(std::rc::Rc::new(move |_, cx| no_pdf_yet(&this, cx)), cx);
        });
    }
}

fn icon_button(
    id: &'static str,
    path: &'static str,
    label: &'static str,
    active: bool,
    theme: &SpectrumTheme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .size(px(24.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded_full()
        .when(active, |d| d.bg(theme.bg_selected))
        .hover(|s| s.bg(theme.bg_hover))
        .cursor_pointer()
        .icon_label(label)
        .key_button(theme)
        .child(
            svg()
                .path(path)
                .size(px(15.))
                .text_color(theme.text_secondary),
        )
        .on_click(on_click)
        .into_any_element()
}

/// The PDF pane before the first PDF: that a compile is running, else how to get one, with the button.
fn no_pdf_yet(weak: &WeakEntity<WorkspaceView>, cx: &mut App) -> AnyElement {
    if weak.read_with(cx, |ws, _| ws.compiling).unwrap_or(false) {
        return div()
            .child(tr(cx, spectrum_i18n::editor::Key::Compiling))
            .into_any_element();
    }
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(12.))
        .child(tr(cx, spectrum_i18n::pdf::Key::CompileToSee))
        .child(
            PillButton::primary("pdf-compile", tr(cx, spectrum_i18n::shell::Key::CmdCompile))
                .on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(crate::actions::CompileProject), cx);
                }),
        )
        .into_any_element()
}

fn accessory(weak: &WeakEntity<WorkspaceView>, has_pdf: bool, cx: &mut App) -> AnyElement {
    let Some(this) = weak.upgrade() else {
        return div().into_any_element();
    };
    let theme = cx.global::<SpectrumTheme>().clone();
    let ws = this.read(cx);
    let shown = ws.pdf_doc.clone();
    let typst = shown.as_ref().is_some_and(|d| extension_is(d, &["typ"]));
    let markdown = ws
        .open_file
        .as_ref()
        .is_some_and(|f| extension_is(f, &["md", "markdown"]));
    let (live, preview) = (ws.extras.live.is_some(), ws.extras.preview.is_some());
    let docs = ws.extras.docs.clone();
    let on = |f: fn(&mut WorkspaceView, &mut Window, &mut Context<WorkspaceView>)| {
        let weak = weak.clone();
        move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
            let _ = weak.update(cx, |w, cx| f(w, window, cx));
        }
    };
    let mut row = div().flex().items_center().gap(px(2.)).min_w_0();
    if docs.len() > 1 {
        let name = shown.as_ref().and_then(|d| d.file_stem()).map_or_else(
            || "PDF".to_owned(),
            |s| format!("{}.pdf", s.to_string_lossy()),
        );
        let pick = weak.clone();
        row = row.child(
            div().min_w_0().overflow_hidden().child(menu_button(
                "pdf-document",
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .max_w(px(140.))
                    .text_size(px(12.))
                    .text_color(theme.text_secondary)
                    .child(div().min_w_0().truncate().child(name))
                    .child(
                        svg()
                            .path("icons/ui/chevron-down.svg")
                            .flex_none()
                            .size(px(12.))
                            .text_color(theme.text_tertiary),
                    ),
                move |mut menu, _, _| {
                    for doc in &docs {
                        let (pick, doc) = (pick.clone(), doc.clone());
                        menu = menu.item(
                            PopupMenuItem::new(slashed(&doc))
                                .checked(shown.as_ref() == Some(&doc))
                                .on_click(move |_, window, cx| {
                                    let doc = doc.clone();
                                    let _ = pick.update(cx, |w, cx| w.show_pdf_of(doc, window, cx));
                                }),
                        );
                    }
                    menu
                },
            )),
        );
    }
    if typst {
        row = row.child(
            div()
                .id("pdf-live")
                .flex_none()
                .h(px(22.))
                .px(px(9.))
                .flex()
                .items_center()
                .rounded_full()
                .text_size(px(12.))
                .border_1()
                .border_color(theme.border)
                .when(live, |d| d.bg(theme.bg_selected).text_color(theme.text))
                .when(!live, |d| d.text_color(theme.text_secondary))
                .hover(|s| s.bg(theme.bg_hover))
                .cursor_pointer()
                .whitespace_nowrap()
                .child(tr(cx, T::Live))
                .on_click(on(WorkspaceView::toggle_live)),
        );
    }
    if markdown {
        row = row.child(icon_button(
            "md-preview",
            if preview {
                "icons/eye-off.svg"
            } else {
                "icons/eye.svg"
            },
            tr(
                cx,
                if preview {
                    T::HidePreview
                } else {
                    T::ShowPreview
                },
            ),
            preview,
            &theme,
            on(WorkspaceView::toggle_preview),
        ));
    }
    if has_pdf {
        row = row.child(icon_button(
            "pdf-download",
            "icons/ui/download.svg",
            tr(cx, T::DownloadPdf),
            false,
            &theme,
            on(WorkspaceView::download_pdf),
        ));
    }
    row.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downloads_are_named_as_finder_names_them() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        assert_eq!(
            download_path(d, "Thesis v1.2.pdf"),
            d.join("Thesis v1.2.pdf")
        );
        std::fs::write(d.join("Thesis v1.2.pdf"), "").unwrap();
        assert_eq!(
            download_path(d, "Thesis v1.2.pdf"),
            d.join("Thesis v1.2 2.pdf")
        );
        std::fs::write(d.join("Thesis v1.2 2.pdf"), "").unwrap();
        assert_eq!(
            download_path(d, "Thesis v1.2.pdf"),
            d.join("Thesis v1.2 3.pdf")
        );
        assert_eq!(
            download_path(d, "Results (2).pdf"),
            d.join("Results (2).pdf")
        );
        let main = Path::new("main.tex");
        assert_eq!(
            download_stem("My: Thesis", Some(main), Some(main)),
            "My Thesis"
        );
        assert_eq!(
            download_stem("P", Some(Path::new("ch/notes.md")), Some(main)),
            "notes"
        );
        assert_eq!(download_stem(" / ", None, None), "document");
    }

    #[test]
    fn a_chapter_names_its_document_and_subfiles_belong_to_theirs() {
        let ch = Path::new("chapters/one.tex");
        assert_eq!(
            tex_root(ch, "% !TEX root = ../main.tex\n\\section{One}"),
            Some(PathBuf::from("main.tex"))
        );
        assert_eq!(
            tex_root(ch, "%!TEX root=..\\thesis.tex"),
            Some(PathBuf::from("thesis.tex"))
        );
        assert_eq!(tex_root(ch, "\\section{One}"), None);
        assert!(part_of_main("\\documentclass[../main.tex]{subfiles}"));
        assert!(!part_of_main(
            "% \\documentclass{standalone}\n\\documentclass{article}"
        ));
    }

    #[test]
    fn the_layout_and_zoom_round_trip() {
        assert_eq!(zoom_of(&zoom_value(Zoom::FitPage)), Zoom::FitPage);
        assert_eq!(zoom_of(&zoom_value(Zoom::Scale(1.25))), Zoom::Scale(1.25));
        assert_eq!(
            zoom_of(&Value::from(99)),
            Zoom::Scale(spectrum_pdf::layout::MAX_ZOOM)
        );
        let memory: Memory = serde_json::from_str(r#"{"layout":{"view":"pdf"}}"#).unwrap();
        assert_eq!(memory.layout.view, "pdf");
        assert!(
            (memory.layout.split - SPLIT).abs() < f32::EPSILON,
            "2.8's default split"
        );
        let memory: Memory = serde_json::from_str(r#"{"layout":{"split":0.7}}"#).unwrap();
        assert!((memory.layout.split - 0.7).abs() < f32::EPSILON);
        assert_eq!(share(600., 400.), Some(0.6));
        assert_eq!(share(990., 10.), Some(0.9));
        assert_eq!(share(0., 0.), None);
        assert!(
            memory.layout.outline_open,
            "unknown keys keep their defaults"
        );
        assert_eq!(
            exported_path(&serde_json::json!({"path": "/a/b.pdf"})),
            Some(PathBuf::from("/a/b.pdf"))
        );
        assert_eq!(exported_path(&Value::Null), None);
    }
}
