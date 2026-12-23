//! The Insert figure and Insert table tools (Blueprint 13, session 2f): one panel over the
//! workspace with a Figure / Table switch. It writes LaTeX, Typst or Markdown through
//! `spectrum_convert::floats` and hands the workspace an [`InsertRequest`]; the workspace saves the
//! images, puts the text at the cursor and adds the packages (`workspace/inserting.rs`).

mod figure;
mod help;
mod images;
pub(crate) mod model;
mod table;
mod widgets;

use figure::FigureTool;
use gpui_kit::{
    App, ClipboardItem, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    KeyBinding, MouseButton, ParentElement, Render, Styled, Subscription, Window, div, prelude::*,
    px,
};
use spectrum_core::UserNotice;
use spectrum_editor::Language;
use spectrum_i18n::research::Key as R;
use spectrum_theme::{SpectrumTheme, ToolbarSlot, editor_font_family};
use spectrum_ui::input::{Sizable as _, Textarea, TextareaState};
use spectrum_ui::{PillButton, SpectrumIcon, Tone, icon, show_notice, tr, tr_fill};
use std::path::PathBuf;
use std::sync::Arc;
use table::TableTool;
use widgets::chip;

gpui_kit::actions!(floats, [CloseFloats, PasteFigure]);

/// The panel's key context.
pub const KEY_CONTEXT: &str = "Floats";

/// Escape closes the panel; the paste key outside a field takes an image.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", CloseFloats, Some(KEY_CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-v", PasteFigure, Some(KEY_CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-v", PasteFigure, Some(KEY_CONTEXT)),
    ]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FloatsTab {
    Figure,
    Table,
}

/// What the panel knows of the project and the open document.
#[derive(Clone, Debug, Default)]
pub struct FloatsContext {
    /// The open document's language; `None` when no document is open (nothing can go in).
    pub language: Option<Language>,
    pub root: PathBuf,
    /// Every project file, with `/` between folders.
    pub files: Vec<String>,
    /// The main file's folder (`""` at the root).
    pub main_dir: String,
    /// The Typst the project compiles with when it pins one (`""`: the built-in one).
    pub typst_version: String,
}

impl FloatsContext {
    fn latex(&self) -> bool {
        !matches!(self.language, Some(Language::Typst | Language::Markdown))
    }
}

/// What the workspace does on Insert at cursor.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InsertRequest {
    /// The figure or table, put on lines of its own at the cursor.
    pub text: String,
    /// LaTeX packages it needs, added to the main file's preamble when missing.
    pub packages: Vec<String>,
    /// Packages that load straight after `\documentclass` (`standalone`).
    pub first: Vec<String>,
    /// Composer diagrams (`.tex`) whose own packages and TikZ libraries the preamble needs too.
    pub diagrams: Vec<String>,
    /// Typst sub-figures: the house definitions go into the open file.
    pub typst_subfigure: bool,
    /// New images to save first (project path, bytes); never over an existing file.
    pub save: Vec<(String, Arc<[u8]>)>,
    /// What to say once it's in.
    pub done: String,
}

pub enum FloatsEvent {
    Insert(InsertRequest),
    Close,
}

/// The generated source and the request that goes with it.
pub(crate) struct Generated {
    pub text: String,
    pub request: InsertRequest,
    /// Why Insert can't run, shown under the source.
    pub problem: Option<String>,
}

pub struct FloatsPanel {
    focus_handle: FocusHandle,
    tab: FloatsTab,
    context: FloatsContext,
    figure: FigureTool,
    table: TableTool,
    /// The generated source, editable; what was last written into it, so typing over it lasts
    /// until an option writes it again (2.8's way).
    source: Entity<TextareaState>,
    written: String,
    source_open: bool,
    help: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<FloatsEvent> for FloatsPanel {}

impl Focusable for FloatsPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl FloatsPanel {
    pub fn new(
        tab: FloatsTab,
        context: FloatsContext,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let source = cx.new(|cx| TextareaState::new(window, cx).auto_grow(8, 12));
        let figure = FigureTool::new(&context, window, cx);
        let table = TableTool::new(window, cx);
        Self {
            focus_handle: cx.focus_handle(),
            tab,
            context,
            figure,
            table,
            source,
            written: String::new(),
            source_open: true,
            help: false,
            _subscriptions: Vec::new(),
        }
    }

    pub fn tab(&self) -> FloatsTab {
        self.tab
    }

    pub fn set_tab(&mut self, tab: FloatsTab, cx: &mut Context<Self>) {
        self.tab = tab;
        cx.notify();
    }

    /// The open document or the project's files changed.
    pub fn set_context(&mut self, context: FloatsContext, cx: &mut Context<Self>) {
        self.figure.refresh_tiles(&context);
        self.context = context;
        cx.notify();
    }

    /// Image files dropped, chosen or pasted: read and converted off the UI thread, then picked.
    pub fn add_files(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        self.tab = FloatsTab::Figure;
        let main_dir = self.context.main_dir.clone();
        let locale = spectrum_ui::locale(cx);
        self.read_images(
            move || {
                paths
                    .iter()
                    .map(|p| images::read_file(p, &main_dir, locale))
                    .collect()
            },
            window,
            cx,
        );
    }

    /// A pasted picture.
    pub fn add_image(
        &mut self,
        image: gpui_kit::Image,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tab = FloatsTab::Figure;
        let main_dir = self.context.main_dir.clone();
        let locale = spectrum_ui::locale(cx);
        self.read_images(
            move || vec![images::from_clipboard(&image, &main_dir, locale)],
            window,
            cx,
        );
    }

    fn read_images(
        &mut self,
        read: impl FnOnce() -> Vec<Result<images::NewImage, String>> + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.figure.busy = true;
        cx.notify();
        let task = cx.background_spawn(async move { read() });
        cx.spawn_in(window, async move |this, cx| {
            let read = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.figure.busy = false;
                for image in read {
                    match image {
                        Ok(image) => this.figure.add_new(image, window, cx),
                        Err(error) => this.figure.error = Some(error),
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Picks a project file (a figure or a composer diagram) in Insert figure: the composer's
    /// Insert as figure, and scripts.
    pub fn pick_project_file(
        &mut self,
        rel: &str,
        several: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tab = FloatsTab::Figure;
        self.figure.pick_project(rel, several, window, cx);
        cx.notify();
    }

    /// Fills Insert figure's caption, label, alt text and the picked images' own captions.
    #[allow(clippy::too_many_arguments, reason = "every field the tool has")]
    pub fn set_figure_text(
        &mut self,
        caption: &str,
        label: &str,
        alt: &str,
        panels: &[&str],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.figure
            .set_text(caption, label, alt, panels, window, cx);
        cx.notify();
    }

    /// Fills Insert table's grid from tab- or comma-separated rows, from its first cell, and sets
    /// the columns' alignment letters (`l c r X S`).
    pub fn set_table(
        &mut self,
        rows: &str,
        align: &[&str],
        caption: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tab = FloatsTab::Table;
        self.table.fill(rows, align, caption, window, cx);
        cx.notify();
    }

    /// The source as it stands (typed over, or generated).
    pub fn source(&self, cx: &App) -> String {
        self.source_text(cx)
    }

    /// The source for what the tool shows now, and what Insert would do.
    pub(crate) fn generated(&self, cx: &App) -> Generated {
        match self.tab {
            FloatsTab::Figure => self.figure.generated(&self.context, cx),
            FloatsTab::Table => self.table.generated(&self.context, cx),
        }
    }

    /// The source as Insert and Copy use it: as typed over, else as generated.
    fn source_text(&self, cx: &App) -> String {
        self.source.read(cx).value().to_string()
    }

    /// Writes the generated source into the editable box when the options changed it.
    fn sync_source(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if text != self.written {
            text.clone_into(&mut self.written);
            let text = text.to_owned();
            self.source
                .update(cx, |s, cx| s.set_value(text, window, cx));
        }
    }

    fn insert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let generated = self.generated(cx);
        if let Some(problem) = generated.problem {
            let notice = UserNotice::new(tr(cx, R::InsertNothingYet), problem);
            show_notice(window, cx, &notice, Tone::Info);
            return;
        }
        let mut request = generated.request;
        request.text = self.source_text(cx);
        // the workspace drops this panel once the text is in; until then (a picture that can't be saved)
        // the captions and choices stay
        cx.emit(FloatsEvent::Insert(request));
        cx.notify();
    }

    fn copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(self.source_text(cx)));
        let what = match self.tab {
            FloatsTab::Figure => tr(cx, R::InsertCopiedFigure),
            FloatsTab::Table => tr(cx, R::InsertCopiedTable),
        };
        show_notice(window, cx, &UserNotice::new(what, ""), Tone::Success);
    }

    fn paste(&mut self, _: &PasteFigure, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            return;
        };
        for entry in item.entries() {
            match entry {
                gpui_kit::ClipboardEntry::ExternalPaths(paths) => {
                    let paths = paths.paths().to_vec();
                    return self.add_files(paths, window, cx);
                }
                gpui_kit::ClipboardEntry::Image(image) if self.tab == FloatsTab::Figure => {
                    return self.add_image(image.clone(), window, cx);
                }
                _ => {}
            }
        }
        if self.tab == FloatsTab::Table
            && let Some(text) = item.text()
        {
            self.table.paste_rows(&text, window, cx);
        }
    }

    fn top_bar(
        &self,
        generated: &Generated,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let tint = |slot| theme.toolbar(slot).text;
        let language = match self.context.language {
            Some(Language::Typst) => "Typst",
            Some(Language::Markdown) => "Markdown",
            _ => "LaTeX",
        };
        let mut packages = generated.request.first.clone();
        packages.extend(generated.request.packages.iter().cloned());
        let chip_text = if !self.context.latex() {
            language.to_owned()
        } else if packages.is_empty() {
            tr_fill(cx, R::InsertNoPackages, &[("language", &language)])
        } else {
            tr_fill(
                cx,
                R::InsertAutoPackages,
                &[("language", &language), ("packages", &packages.join(", "))],
            )
        };
        let (figure, table) = (tr(cx, R::InsertTabFigure), tr(cx, R::InsertTabTable));
        let tab = |id, label: &'static str, glyph, slot, which: FloatsTab| {
            let on = self.tab == which;
            chip(id, label, on, tint(slot), theme)
                .when(on, |d| {
                    d.child(icon(glyph, 12., tint(slot))).flex_row_reverse()
                })
                .on_click(cx.listener(move |this, _, _, cx| this.set_tab(which, cx)))
        };
        let packages_chip = div()
            .min_w(px(60.))
            .flex_shrink(1.)
            .px(px(6.))
            .h(px(22.))
            .flex()
            .items_center()
            .rounded(px(6.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.bg_panel)
            .text_size(px(10.))
            .font_family(editor_font_family())
            .text_color(theme.text_secondary)
            .child(div().truncate().child(chip_text));
        // the tool's own controls wrap; the buttons on the right never do
        div()
            .flex_none()
            .flex()
            .items_start()
            .gap(px(6.))
            .px(px(10.))
            .py(px(7.))
            .bg(theme.bg_subtle)
            .rounded_t(px(15.))
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .child(tab(
                        "tab-figure",
                        figure,
                        SpectrumIcon::Figure,
                        ToolbarSlot::Figure,
                        FloatsTab::Figure,
                    ))
                    .child(tab(
                        "tab-table",
                        table,
                        SpectrumIcon::Table,
                        ToolbarSlot::Table,
                        FloatsTab::Table,
                    ))
                    .children(match self.tab {
                        FloatsTab::Figure => None,
                        FloatsTab::Table => Some(self.table.top_controls(&self.context, theme, cx)),
                    })
                    .child(packages_chip),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        PillButton::secondary("copy-source", tr(cx, R::InsertCopySource))
                            .on_click(cx.listener(|this, _, window, cx| this.copy(window, cx))),
                    )
                    .child(
                        PillButton::primary("insert-at-cursor", tr(cx, R::InsertAtCursor))
                            .disabled(generated.problem.is_some())
                            .on_click(cx.listener(|this, _, window, cx| this.insert(window, cx))),
                    )
                    .child(
                        spectrum_ui::IconButton::plain(
                            "close-floats",
                            spectrum_ui::IconName::X,
                            theme,
                        )
                        .tooltip(tr(cx, R::InsertCloseTip))
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(FloatsEvent::Close))),
                    ),
            )
    }

    /// The folded, editable source and the key to the options.
    fn source_box(
        &self,
        generated: &Generated,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let hover = theme.bg_hover;
        let open = self.source_open;
        let auto = generated.request.packages.clone();
        div()
            .flex()
            .flex_col()
            .rounded(px(8.))
            .border_1()
            .border_color(theme.border)
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .px(px(8.))
                    .py(px(4.))
                    .bg(theme.bg_subtle)
                    .rounded_t(px(7.))
                    .when(!open, |d| d.rounded_b(px(7.)))
                    .when(open, |d| d.border_b_1().border_color(theme.border))
                    .text_size(px(10.))
                    .text_color(theme.text_secondary)
                    .child(
                        div()
                            .id("source-toggle")
                            .flex()
                            .items_center()
                            .gap(px(3.))
                            .cursor_pointer()
                            .rounded(px(4.))
                            .hover(move |s| s.bg(hover))
                            .child(icon(
                                if open {
                                    SpectrumIcon::ChevronDown
                                } else {
                                    SpectrumIcon::ChevronRight
                                },
                                10.,
                                theme.text_tertiary,
                            ))
                            .child(tr(cx, R::InsertGeneratedSource))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.source_open = !this.source_open;
                                cx.notify();
                            })),
                    )
                    .when(
                        self.tab == FloatsTab::Table && !auto.is_empty() && self.context.latex(),
                        |d| {
                            d.child(tr_fill(
                                cx,
                                R::InsertAutoAdds,
                                &[("packages", &auto.join(", "))],
                            ))
                        },
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .id("options-help")
                            .cursor_pointer()
                            .rounded(px(4.))
                            .hover(move |s| s.bg(hover))
                            .child(tr(
                                cx,
                                if self.help {
                                    R::InsertHideKey
                                } else {
                                    R::InsertShowKey
                                },
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.help = !this.help;
                                cx.notify();
                            })),
                    ),
            )
            .when(open, |d| {
                d.child(
                    div()
                        .bg(theme.bg_code)
                        .px(px(4.))
                        .py(px(2.))
                        .text_size(px(11.))
                        .font_family(editor_font_family())
                        .child(Textarea::new(&self.source).appearance(false).xsmall()),
                )
            })
            .children(generated.problem.as_ref().map(|p| {
                div()
                    .px(px(8.))
                    .py(px(4.))
                    .child(widgets::note(theme, p, false))
            }))
            .when(self.help, |d| {
                d.child(help::key(self.tab, theme, spectrum_ui::locale(cx)))
            })
    }
}

impl Render for FloatsPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let generated = self.generated(cx);
        self.sync_source(&generated.text, window, cx);
        let viewport = window.viewport_size();
        let width = (viewport.width - px(32.)).min(px(1100.));
        // two columns as the plan draws them; one under the other when the window is narrow
        let wide = width >= px(900.);
        let (left, right) = match self.tab {
            FloatsTab::Figure => (
                self.figure
                    .left(&self.context, &theme, cx)
                    .into_any_element(),
                self.figure
                    .right(&self.context, &theme, cx)
                    .into_any_element(),
            ),
            FloatsTab::Table => (
                self.table
                    .left(&self.context, &theme, cx)
                    .into_any_element(),
                self.table
                    .right(&self.context, &theme, cx)
                    .into_any_element(),
            ),
        };
        let source = self.source_box(&generated, &theme, cx);
        let column = || div().flex().flex_col().gap(px(10.)).min_w_0().p(px(14.));
        div()
            .id("floats-backdrop")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|_, _: &CloseFloats, _, cx| cx.emit(FloatsEvent::Close)))
            .on_action(cx.listener(Self::paste))
            .on_drop(
                cx.listener(|this, paths: &gpui_kit::ExternalPaths, window, cx| {
                    this.add_files(paths.paths().to_vec(), window, cx);
                }),
            )
            .occlude()
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .items_start()
            .pt(px(40.))
            .bg(gpui_kit::black().opacity(if theme.is_dark() { 0.3 } else { 0.12 }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.emit(FloatsEvent::Close)),
            )
            .child(
                div()
                    .id("floats-panel")
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .w(width)
                    .max_h(viewport.height - px(64.))
                    .flex()
                    .flex_col()
                    .bg(theme.bg_panel)
                    .text_color(theme.text)
                    .border_1()
                    .border_color(theme.border_strong)
                    .rounded(px(16.))
                    .shadow_lg()
                    .overflow_hidden()
                    .child(self.top_bar(&generated, &theme, cx))
                    .child(
                        div()
                            .id("floats-body")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .flex()
                            .when(!wide, Styled::flex_col)
                            .child(
                                column()
                                    .when(wide, |d| {
                                        d.flex_basis(px(0.))
                                            .flex_grow(match self.tab {
                                                FloatsTab::Figure => 1.05,
                                                FloatsTab::Table => 1.35,
                                            })
                                            .border_r_1()
                                            .border_color(theme.border)
                                    })
                                    .child(left),
                            )
                            .child(
                                column()
                                    .when(wide, |d| {
                                        d.flex_basis(px(0.)).flex_grow(match self.tab {
                                            FloatsTab::Figure => 1.15,
                                            FloatsTab::Table => 0.95,
                                        })
                                    })
                                    .child(right)
                                    .child(source),
                            ),
                    ),
            )
    }
}
