// the `_task` is held to keep the work running; assigning another cancels it
#![allow(clippy::used_underscore_binding)]

//! The completion list under the cursor: Spectrum's own items (worked out on the background
//! executor as typing goes on) with the language server's merged in, fuzzy-ranked, driven from
//! the keyboard (Up, Down, Page Up/Down, Return or Tab, Escape), with a pane beside it for the
//! selected item's documentation. The server is asked through [`LanguageEvent::Complete`] and
//! answers with [`EditorView::add_server_completions`].

use std::sync::Arc;

use gpui::{
    AnyElement, Context, FontWeight, HighlightStyle, IntoElement, SharedString, StyledText, Task,
    div, prelude::*, px,
};
use spectrum_theme::{RADIUS_CARD, SpectrumTheme, ToolbarSlot};
use spectrum_ui::{SpectrumIcon, icon};

use super::{EditorView, LanguageEvent, TypingSettings};
use crate::{
    CompletionInsert, CompletionItem, CompletionKind, CompletionRequest, Edit, EditKind, Language,
    ProjectWords, RankedItem, Selection, SelectionSet, Transaction, complete, merge, rank,
    shared_start,
};

/// Rows the list shows at once.
const ROWS: usize = 8;
const ROW_HEIGHT: f32 = 26.;
const LIST_WIDTH: f32 = 340.;
const DOCS_WIDTH: f32 = 260.;

#[derive(Default)]
pub(crate) struct CompletionState {
    /// What the project holds, and this file's project path.
    project: Option<(Arc<ProjectWords>, String)>,
    menu: Option<Menu>,
    _task: Option<Task<()>>,
}

struct Menu {
    own: Vec<CompletionItem>,
    server: Vec<CompletionItem>,
    /// The reference library's (Zotero), listed under the rest.
    library: Vec<CompletionItem>,
    items: Vec<CompletionItem>,
    shown: Vec<RankedItem>,
    selected: usize,
    /// The first row on screen.
    top: usize,
}

impl Menu {
    fn start(&self) -> usize {
        self.items.iter().map(|i| i.from).min().unwrap_or(0)
    }
}

fn kind_look(kind: CompletionKind) -> (SpectrumIcon, ToolbarSlot) {
    match kind {
        CompletionKind::Command => (SpectrumIcon::Insert, ToolbarSlot::Insert),
        CompletionKind::Environment => (SpectrumIcon::Outline, ToolbarSlot::Table),
        CompletionKind::Label => (SpectrumIcon::Figure, ToolbarSlot::Figure),
        CompletionKind::Citation => (SpectrumIcon::Cite, ToolbarSlot::Insights),
        CompletionKind::File => (SpectrumIcon::FileText, ToolbarSlot::Diagram),
        CompletionKind::Snippet => (SpectrumIcon::Snippets, ToolbarSlot::Jyutping),
        CompletionKind::Function | CompletionKind::Keyword => {
            (SpectrumIcon::Tools, ToolbarSlot::Tools)
        }
        CompletionKind::Unit => (SpectrumIcon::Table, ToolbarSlot::Table),
        CompletionKind::Variable | CompletionKind::Text => {
            (SpectrumIcon::File, ToolbarSlot::Grammar)
        }
    }
}

impl EditorView {
    /// What completions name from the project (labels, citations, files, the other files'
    /// commands), and this file's project path so its own stale scan is skipped.
    pub fn set_completion_project(&mut self, project: Arc<ProjectWords>, file: String) {
        self.completion.project = Some((project, file));
    }

    pub fn is_completing(&self) -> bool {
        self.completion.menu.is_some()
    }

    /// The labels the list shows, best first.
    pub fn completion_labels(&self) -> Vec<String> {
        self.completion.menu.as_ref().map_or_else(Vec::new, |m| {
            m.shown
                .iter()
                .map(|r| m.items[r.index].label.clone())
                .collect()
        })
    }

    /// After a key typed text: opens or narrows the list when the text starts or goes on with
    /// something it completes, else closes it.
    pub(crate) fn typed_for_completion(&mut self, text: &str, cx: &mut Context<Self>) {
        let Some(last) = text.chars().last() else {
            return;
        };
        let goes_on = last.is_alphanumeric() || "\\{,@#/_:-*".contains(last);
        if goes_on || (self.is_completing() && !last.is_whitespace()) {
            self.show_completions(false, cx);
        } else {
            self.close_completions(cx);
        }
    }

    /// Works out the list at the cursor on the background executor, and asks the server too.
    /// `explicit` (Ctrl-Space) adds the user's snippets.
    pub fn show_completions(&mut self, explicit: bool, cx: &mut Context<Self>) {
        let document = self.document.read(cx);
        let language = document.language();
        if language.is_none() || self.selections.len() > 1 || !self.selections.primary().is_empty()
        {
            self.close_completions(cx);
            return;
        }
        let rope = document.buffer().rope().clone();
        let version = document.document().version();
        let cursor = self.selections.primary().head;
        let (project, file) = self
            .completion
            .project
            .clone()
            .unwrap_or_else(|| (Arc::new(ProjectWords::default()), String::new()));
        let snippets = if explicit {
            TypingSettings::get(cx).snippets.to_vec()
        } else {
            Vec::new()
        };
        let locale = spectrum_ui::locale(cx);
        if matches!(
            language,
            Some(Language::Latex | Language::Bibtex | Language::Typst)
        ) {
            cx.emit(LanguageEvent::Complete {
                offset: cursor,
                explicit,
            });
        }
        let work = cx.background_executor().spawn(async move {
            let request = CompletionRequest {
                text: rope.to_string(),
                cursor,
                language,
                file,
                explicit,
                snippets,
                locale,
            };
            complete(&request, &project)
        });
        self.completion._task = Some(cx.spawn(async move |this, cx| {
            let own = work.await;
            let _ = this.update(cx, |this, cx| {
                let same = this.document.read(cx).document().version() == version
                    && this.selections.primary().head == cursor;
                if same {
                    this.own_completions(own, cx);
                }
            });
        }));
    }

    fn own_completions(&mut self, own: Vec<CompletionItem>, cx: &mut Context<Self>) {
        let (server, library) = match self.completion.menu.take() {
            Some(menu) => (menu.server, menu.library),
            None => (Vec::new(), Vec::new()),
        };
        self.completion.menu = Some(Menu {
            own,
            server,
            library,
            items: Vec::new(),
            shown: Vec::new(),
            selected: 0,
            top: 0,
        });
        self.rerank(cx);
    }

    /// The language server's items for the list asked for at `offset`. Items starting after the
    /// cursor, or on another line, are dropped.
    pub fn add_server_completions(
        &mut self,
        offset: usize,
        items: Vec<CompletionItem>,
        cx: &mut Context<Self>,
    ) {
        let buffer = self.document.read(cx).buffer();
        let head = self.selections.primary().head;
        let line = buffer.offset_to_point(head).line;
        if offset > head || buffer.offset_to_point(offset).line != line {
            return;
        }
        let items: Vec<CompletionItem> = items
            .into_iter()
            .filter(|i| i.from <= head && buffer.offset_to_point(i.from).line == line)
            .map(|mut i| {
                i.server = true;
                i
            })
            .collect();
        match &mut self.completion.menu {
            Some(menu) => menu.server = items,
            None if items.is_empty() => return,
            None => {
                self.completion.menu = Some(Menu {
                    own: Vec::new(),
                    server: items,
                    library: Vec::new(),
                    items: Vec::new(),
                    shown: Vec::new(),
                    selected: 0,
                    top: 0,
                });
            }
        }
        self.rerank(cx);
    }

    /// The reference library's items for the list asked for at `offset` (each answer replaces the
    /// last; an empty one takes them away). Shown with the Zotero mark under the rest; each should
    /// carry its item key in `library`.
    pub fn add_library_completions(
        &mut self,
        offset: usize,
        items: Vec<CompletionItem>,
        cx: &mut Context<Self>,
    ) {
        let buffer = self.document.read(cx).buffer();
        let head = self.selections.primary().head;
        let line = buffer.offset_to_point(head).line;
        if offset > head || buffer.offset_to_point(offset).line != line {
            return;
        }
        let items: Vec<CompletionItem> = items
            .into_iter()
            .filter(|i| i.from <= head && buffer.offset_to_point(i.from).line == line)
            .collect();
        match &mut self.completion.menu {
            Some(menu) => menu.library = items,
            None if items.is_empty() => return,
            None => {
                self.completion.menu = Some(Menu {
                    own: Vec::new(),
                    server: Vec::new(),
                    library: items,
                    items: Vec::new(),
                    shown: Vec::new(),
                    selected: 0,
                    top: 0,
                });
            }
        }
        self.rerank(cx);
    }

    fn rerank(&mut self, cx: &mut Context<Self>) {
        let text = self.document.read(cx).buffer().text();
        let head = self.selections.primary().head;
        let Some(menu) = &mut self.completion.menu else {
            return;
        };
        let kept = menu
            .shown
            .get(menu.selected)
            .map(|r| menu.items[r.index].label.clone());
        let own: Vec<CompletionItem> = menu.own.iter().chain(&menu.library).cloned().collect();
        menu.items = merge(&own, &menu.server);
        menu.shown = rank(&menu.items, &text, head);
        if menu.shown.is_empty() {
            self.close_completions(cx);
            return;
        }
        menu.selected = kept
            .and_then(|label| {
                menu.shown
                    .iter()
                    .position(|r| menu.items[r.index].label == label)
            })
            .unwrap_or(0);
        menu.top = menu.top.min(menu.selected);
        cx.notify();
    }

    pub(crate) fn close_completions(&mut self, cx: &mut Context<Self>) {
        self.completion._task = None;
        if self.completion.menu.take().is_some() {
            cx.notify();
        }
    }

    /// Closes the list when the cursor leaves what it completes.
    pub(crate) fn completion_follows_cursor(&mut self, cx: &mut Context<Self>) {
        let Some(menu) = &self.completion.menu else {
            return;
        };
        let buffer = self.document.read(cx).buffer();
        let head = self.selections.primary().head;
        let start = menu.start();
        let left = self.selections.len() > 1
            || head < start
            || buffer.offset_to_point(head).line != buffer.offset_to_point(start).line;
        if left {
            self.close_completions(cx);
        }
    }

    /// A key while the list shows; `true` when the list used it.
    pub(crate) fn completion_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let Some(menu) = &mut self.completion.menu else {
            return false;
        };
        let count = menu.shown.len();
        match key {
            "up" => menu.selected = (menu.selected + count - 1) % count,
            "down" => menu.selected = (menu.selected + 1) % count,
            "pageup" => menu.selected = menu.selected.saturating_sub(ROWS),
            "pagedown" => menu.selected = (menu.selected + ROWS).min(count - 1),
            "enter" => {
                let selected = menu.selected;
                self.accept_completion(selected, cx);
                return true;
            }
            "tab" => {
                self.complete_or_accept(cx);
                return true;
            }
            "escape" => {
                self.close_completions(cx);
                return true;
            }
            _ => return false,
        }
        if menu.selected < menu.top {
            menu.top = menu.selected;
        } else if menu.selected >= menu.top + ROWS {
            menu.top = menu.selected + 1 - ROWS;
        }
        cx.notify();
        true
    }

    /// Tab: fills in what the listed commands share (`\beg` to `\begin{`), else takes the
    /// selected item.
    fn complete_or_accept(&mut self, cx: &mut Context<Self>) {
        let Some(menu) = &self.completion.menu else {
            return;
        };
        let head = self.selections.primary().head;
        let buffer = self.document.read(cx).buffer();
        let start = menu.start();
        let typed = buffer.slice(start..head).to_string();
        let labels: Vec<&str> = menu
            .shown
            .iter()
            .map(|r| menu.items[r.index].label.as_str())
            .collect();
        let Some(shared) = shared_start(&typed, &labels) else {
            let selected = menu.selected;
            self.accept_completion(selected, cx);
            return;
        };
        let text = format!("\\{}", &shared[1..]);
        let tx = Transaction::new(vec![Edit::new(start..head, &text)])
            .with_selections(SelectionSet::cursor(start + text.len()))
            .with_kind(EditKind::Insert);
        self.edit_own(tx, cx);
        self.show_completions(false, cx);
    }

    /// Puts the shown item at `row` in the text.
    pub fn accept_completion(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(menu) = self.completion.menu.take() else {
            return;
        };
        self.completion._task = None;
        let Some(item) = menu.shown.get(row).map(|r| menu.items[r.index].clone()) else {
            return;
        };
        let buffer = self.document.read(cx).buffer();
        let head = self.selections.primary().head;
        let range = buffer.clip_range(item.from.min(head)..head + item.past);
        let reopen = item.label.ends_with("{}");
        match &item.insert {
            CompletionInsert::Text(text) => {
                let tx = Transaction::new(vec![Edit::new(range.clone(), text)])
                    .with_selections(SelectionSet::cursor(range.start + text.len()))
                    .with_kind(EditKind::Other);
                self.edit_own(tx, cx);
            }
            CompletionInsert::Snippet(body) => {
                if !self.insert_snippet_body(body, range.clone(), cx) {
                    // a body the snippet reader refuses goes in as it is
                    let tx = Transaction::new(vec![Edit::new(range.clone(), body)])
                        .with_selections(Selection::cursor(range.start + body.len()).into())
                        .with_kind(EditKind::Other);
                    self.edit_own(tx, cx);
                }
            }
        }
        if let (Some(item_key), CompletionInsert::Text(key)) = (&item.library, &item.insert) {
            cx.emit(LanguageEvent::LibraryPicked {
                item_key: item_key.clone(),
                key: key.clone(),
                at: range.start,
            });
        }
        cx.notify();
        // picking \ref{} or \cite{} lists what goes in its braces
        if reopen {
            self.show_completions(false, cx);
        }
    }

    /// The list (and the documentation pane), under the start of what it completes.
    #[allow(clippy::too_many_lines, clippy::cast_precision_loss)]
    pub(crate) fn completion_popover(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.completion.menu.as_ref()?;
        let frame = self.frame.as_ref()?;
        let caret = self.caret_bounds(menu.start(), cx)?;
        let theme = cx.global::<SpectrumTheme>().clone();
        let font = frame.look.font.family.clone();
        let rows = menu.shown.len().min(ROWS);
        let height = px(ROW_HEIGHT * rows as f32 + 8.);
        let width = frame.bounds.size.width;
        // 340 px, or the pane less its margins in a narrow pane
        let list_w = px(LIST_WIDTH).min(width - px(16.));
        let left = (caret.left() - frame.bounds.left() - px(30.))
            .min(width - list_w - px(8.))
            .max(px(8.));
        let below = caret.bottom() - frame.bounds.top() + px(4.);
        let top = if below + height > frame.bounds.size.height {
            (caret.top() - frame.bounds.top() - height - px(4.)).max(px(0.))
        } else {
            below
        };
        let list = menu
            .shown
            .iter()
            .enumerate()
            .skip(menu.top)
            .take(ROWS)
            .map(|(row, ranked)| {
                let item = &menu.items[ranked.index];
                let selected = row == menu.selected;
                let (mut glyph, slot) = kind_look(item.kind);
                if item.library.is_some() {
                    glyph = SpectrumIcon::Zotero;
                }
                let calm = theme.toolbar(slot);
                let label = StyledText::new(SharedString::from(item.label.clone()))
                    .with_highlights(ranked.ranges.iter().map(|r| {
                        (
                            r.clone(),
                            // Blueprint 10's matched letters: bold, not coloured
                            HighlightStyle {
                                font_weight: Some(FontWeight::BOLD),
                                ..HighlightStyle::default()
                            },
                        )
                    }));
                div()
                    .id(("completion", row))
                    .h(px(ROW_HEIGHT))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(px(8.))
                    .when(selected, |d| {
                        d.bg(theme.toolbar(ToolbarSlot::Grammar).active)
                    })
                    .hover(|s| s.bg(theme.bg_hover))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| this.accept_completion(row, cx)))
                    .child(icon(glyph, 14., calm.fg))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(font.clone())
                            .text_size(px(13.))
                            .text_color(theme.text)
                            .child(label),
                    )
                    .children(item.detail.clone().map(|detail| {
                        div()
                            .flex_none()
                            .max_w(px(130.))
                            .truncate()
                            .text_size(px(11.))
                            .text_color(theme.text_tertiary)
                            .child(detail)
                    }))
            });
        let docs = menu
            .shown
            .get(menu.selected)
            .and_then(|r| menu.items[r.index].documentation.clone())
            .filter(|d| !d.trim().is_empty())
            .filter(|_| left + list_w + px(DOCS_WIDTH + 12.) < width)
            .map(|doc| {
                div()
                    .occlude()
                    .w(px(DOCS_WIDTH))
                    .max_h(px(ROW_HEIGHT * ROWS as f32 + 8.))
                    .overflow_hidden()
                    .p(px(10.))
                    .bg(theme.bg_panel)
                    .border_1()
                    .border_color(theme.border)
                    .rounded(px(RADIUS_CARD))
                    .shadow_md()
                    .text_size(px(12.))
                    .text_color(theme.text_secondary)
                    .children(
                        doc.lines()
                            .map(|line| div().child(line.to_owned()))
                            .collect::<Vec<_>>(),
                    )
            });
        Some(
            div()
                .absolute()
                .left(left)
                .top(top)
                .flex()
                .items_start()
                .gap(px(6.))
                .child(
                    div()
                        .id("completion-list")
                        .occlude()
                        .w(list_w)
                        .h(height)
                        .p(px(4.))
                        .bg(theme.bg_panel)
                        .border_1()
                        .border_color(theme.border)
                        .rounded(px(RADIUS_CARD))
                        .shadow_md()
                        .children(list),
                )
                .children(docs)
                .into_any_element(),
        )
    }
}
