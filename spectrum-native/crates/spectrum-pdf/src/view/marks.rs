//! What the reader adds on the pages: a text selection (drag; Option/Alt-double-click a word, since a plain double
//! click is SyncTeX's jump; triple-click a line; Select all on a page; Copy), sticky notes (2.8's pins, listed in
//! the sidebar's Notes tab), and the right-click menu that adds a note or a to-do where it was opened.

use super::{PdfPanel, PdfPanelEvent, SidebarTab};
use crate::engine::DocId;
use crate::nav::PdfTarget;
use crate::select::{Letters, hit, line_at, text_of, word_at};
use crate::text::{PageBox, match_boxes};
use gpui_kit::{
    AnyElement, ClipboardItem, Context, FontWeight, InteractiveElement, IntoElement,
    MouseDownEvent, MouseMoveEvent, ParentElement, Pixels, Point, SharedString,
    StatefulInteractiveElement, Styled, Task, div, prelude::*, px,
};
use spectrum_theme::{SpectrumTheme, ToolbarSlot};
use spectrum_ui::i18n::Message as _;
use spectrum_ui::i18n::pdf::Key as T;
use spectrum_ui::menu::{PopupMenu, PopupMenuItem};
use spectrum_ui::{IconLabel as _, SpectrumIcon, icon, tip, tr};
use std::collections::HashMap;

/// A sticky note on the shown PDF: page 0-based, its point in PDF points from the page's top left.
#[derive(Debug, Clone, PartialEq)]
pub struct NoteMark {
    pub id: String,
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub text: String,
}

/// A place in the text: (page, letter index).
type At = (usize, usize);

#[derive(Default)]
pub(super) struct Marks {
    letters: HashMap<usize, Letters>,
    letters_doc: Option<DocId>,
    letter_tasks: HashMap<usize, Task<()>>,
    /// The selection's anchor and head.
    selection: Option<(At, At)>,
    selecting: bool,
    /// Where the right-click menu was opened: page and point.
    pub menu_at: Option<(usize, f32, f32)>,
    pub notes: Vec<NoteMark>,
}

impl PdfPanel {
    /// The shown PDF's sticky notes (the app gives those of the document showing).
    pub fn set_notes(&mut self, notes: Vec<NoteMark>, cx: &mut Context<Self>) {
        if notes != self.marks.notes {
            self.marks.notes = notes;
            cx.notify();
        }
    }

    pub fn notes(&self) -> &[NoteMark] {
        &self.marks.notes
    }

    /// Reads the letters of the pages in view (for selecting) once per document.
    pub(super) fn want_letters(&mut self, pages: std::ops::Range<usize>, cx: &mut Context<Self>) {
        let (Ok(engine), Some(doc)) = (&self.engine, &self.shown) else {
            return;
        };
        let id = doc.id;
        if self.marks.letters_doc != Some(id) {
            self.marks.letters.clear();
            self.marks.letter_tasks.clear();
            self.marks.selection = None;
            self.marks.letters_doc = Some(id);
        }
        for page in pages {
            if self.marks.letters.contains_key(&page) || self.marks.letter_tasks.contains_key(&page)
            {
                continue;
            }
            let reading = engine.letters(id, u32::try_from(page).unwrap_or(u32::MAX));
            let task = cx.spawn(async move |this, cx| {
                let letters = reading.await;
                let _ = this.update(cx, |p, _| {
                    if p.marks.letters_doc == Some(id) {
                        p.marks.letter_tasks.remove(&page);
                        if let Ok(letters) = letters {
                            p.marks.letters.insert(page, letters);
                        }
                    }
                });
            });
            self.marks.letter_tasks.insert(page, task);
        }
    }

    fn at(&self, position: Point<Pixels>) -> Option<At> {
        let (page, x, y) = self.point_on_page(position)?;
        let letters = self.marks.letters.get(&page)?;
        Some((page, hit(letters, x, y)?))
    }

    /// A press on the pages: starts a selection, or picks a word (Option/Alt-double-click) or a line (triple).
    /// Returns whether it was the selection's (a plain double click stays SyncTeX's).
    pub(super) fn select_down(&mut self, e: &MouseDownEvent, cx: &mut Context<Self>) -> bool {
        let Some((page, ix)) = self.at(e.position) else {
            if self.marks.selection.take().is_some() {
                cx.notify();
            }
            return false;
        };
        let letters = &self.marks.letters[&page];
        let range = match e.click_count {
            1 => {
                self.marks.selection = None;
                self.marks.selecting = self.link_at(e.position).is_none();
                cx.notify();
                if self.marks.selecting {
                    self.marks.selection = Some(((page, ix), (page, ix)));
                }
                return false;
            }
            2 if e.modifiers.alt => word_at(letters, ix),
            3 => line_at(letters, ix),
            _ => return false,
        };
        self.marks.selection = Some(((page, range.start), (page, range.end)));
        self.marks.selecting = false;
        cx.notify();
        true
    }

    pub(super) fn select_move(&mut self, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !self.marks.selecting || e.pressed_button != Some(gpui_kit::MouseButton::Left) {
            self.marks.selecting &= e.pressed_button.is_some();
            return;
        }
        if let (Some(head), Some((anchor, _))) = (self.at(e.position), self.marks.selection)
            && self.marks.selection != Some((anchor, head))
        {
            self.marks.selection = Some((anchor, head));
            cx.notify();
        }
    }

    /// The press ended; whether it made a selection (so a link under it isn't followed).
    pub(super) fn select_up(&mut self) -> bool {
        self.marks.selecting = false;
        self.marks.selection.is_some_and(|(a, h)| a != h)
    }

    /// The selection, ordered, per page: (page, letter range).
    fn selected_ranges(&self) -> Vec<(usize, std::ops::Range<usize>)> {
        let Some((a, h)) = self.marks.selection else {
            return Vec::new();
        };
        let (start, end) = if a <= h { (a, h) } else { (h, a) };
        (start.0..=end.0)
            .filter_map(|page| {
                let len = self.marks.letters.get(&page)?.len();
                let from = if page == start.0 { start.1 } else { 0 };
                let to = if page == end.0 { end.1 } else { len };
                (to > from).then(|| (page, from.min(len)..to.min(len)))
            })
            .collect()
    }

    /// The selected text, as it copies; `None` without a selection.
    pub fn selected_text(&self) -> Option<String> {
        let parts: Vec<String> = self
            .selected_ranges()
            .into_iter()
            .map(|(page, r)| text_of(&self.marks.letters[&page][r]))
            .collect();
        let text = parts.join("\n");
        (!text.trim().is_empty()).then_some(text)
    }

    /// Copies the selection (Cmd/Ctrl+C, the menu's Copy).
    pub fn copy_selection(&self, cx: &mut Context<Self>) {
        if let Some(text) = self.selected_text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    /// Selects all of a page's text (0-based); the page in view when `None`.
    pub fn select_page(&mut self, page: Option<usize>, cx: &mut Context<Self>) {
        let Some(page) = page.or_else(|| self.page().map(|(p, _)| p)) else {
            return;
        };
        if let Some(letters) = self.marks.letters.get(&page) {
            self.marks.selection = Some(((page, 0), (page, letters.len())));
            cx.notify();
        } else {
            self.want_letters(page..page + 1, cx);
        }
    }

    pub fn clear_selection(&mut self, cx: &mut Context<Self>) {
        if self.marks.selection.take().is_some() {
            cx.notify();
        }
    }

    /// The selection's boxes on a page, one per line.
    pub(super) fn selection_boxes(&self, page: usize) -> Vec<PageBox> {
        self.selected_ranges()
            .into_iter()
            .filter(|(p, _)| *p == page)
            .flat_map(|(p, r)| match_boxes(&self.marks.letters[&p][r]))
            .collect()
    }

    /// The selection and note pins drawn on a page at `scale`.
    pub(super) fn page_marks(
        &self,
        page: usize,
        scale: f32,
        theme: &SpectrumTheme,
    ) -> Vec<AnyElement> {
        let calm = theme.toolbar(ToolbarSlot::Grammar);
        let mut out: Vec<AnyElement> = self
            .selection_boxes(page)
            .into_iter()
            .map(|b| {
                div()
                    .absolute()
                    .left(px(b.x * scale - 1.))
                    .top(px(b.y * scale - 1.))
                    .w(px(b.width * scale + 2.))
                    .h(px(b.height * scale + 2.))
                    .rounded(px(2.))
                    .bg(calm.fg.opacity(0.26))
                    .into_any_element()
            })
            .collect();
        let pin = theme.toolbar(ToolbarSlot::Table).fg;
        for note in self.marks.notes.iter().filter(|n| n.page == page) {
            out.push(
                div()
                    .id(SharedString::from(format!("pdf-note-{}", note.id)))
                    .absolute()
                    .left(px(note.x * scale - 7.))
                    .top(px(note.y * scale - 7.))
                    .size(px(14.))
                    .rounded_full()
                    .border_2()
                    .border_color(theme.bg_panel)
                    .bg(pin)
                    .shadow_sm()
                    .tooltip(tip(note.text.clone()))
                    .into_any_element(),
            );
        }
        out
    }

    /// The pages with their right-click menu, which remembers where it was opened.
    pub(super) fn with_page_menu(
        pages: gpui_kit::Stateful<gpui_kit::Div>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        use spectrum_ui::menu::ContextMenuExt as _;
        let weak = cx.entity().downgrade();
        pages
            .on_mouse_down(
                gpui_kit::MouseButton::Right,
                cx.listener(|this, e: &MouseDownEvent, _, _| {
                    this.marks.menu_at = this.point_on_page(e.position);
                }),
            )
            .context_menu(move |menu, _, cx| {
                let Some(panel) = weak.upgrade() else {
                    return menu;
                };
                let parts = panel.read(cx).menu_parts();
                page_menu(menu, weak.clone(), parts, spectrum_ui::locale(cx))
            })
    }

    /// What the right-click menu needs: whether there is text to copy, and where it was opened.
    pub(super) fn menu_parts(&self) -> (bool, Option<(usize, f32, f32)>) {
        (
            self.selected_text().is_some(),
            self.marks
                .menu_at
                .or_else(|| self.page().map(|(page, _)| (page, 36., 36.))),
        )
    }
}

/// The pages' right-click menu: Copy, Select all on the page, Add a note here, Add to-do here, Send page to agent.
pub(super) fn page_menu(
    menu: PopupMenu,
    weak: gpui_kit::WeakEntity<PdfPanel>,
    (has_text, at): (bool, Option<(usize, f32, f32)>),
    locale: spectrum_ui::i18n::Locale,
) -> PopupMenu {
    {
        let act = move |f: fn(&mut PdfPanel, (usize, f32, f32), &mut Context<PdfPanel>)| {
            let weak = weak.clone();
            move |_: &gpui_kit::ClickEvent, _: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
                let _ = weak.update(cx, |p, cx| {
                    if let Some(at) = at {
                        f(p, at, cx);
                    }
                });
            }
        };
        menu.item(
            PopupMenuItem::new(T::Copy.text(locale))
                .disabled(!has_text)
                .on_click(act(|p, _, cx| p.copy_selection(cx))),
        )
        .item(
            PopupMenuItem::new(T::SelectAllOnPage.text(locale)).on_click(act(
                |p, (page, ..), cx| {
                    p.select_page(Some(page), cx);
                },
            )),
        )
        .separator()
        .item(
            PopupMenuItem::new(T::AddNoteHere.text(locale)).on_click(act(|_, (page, x, y), cx| {
                cx.emit(PdfPanelEvent::AddNote { page, x, y });
            })),
        )
        .item(
            PopupMenuItem::new(T::AddTodoHere.text(locale)).on_click(act(|_, (page, ..), cx| {
                cx.emit(PdfPanelEvent::AddTodo { page });
            })),
        )
        .separator()
        .item(
            PopupMenuItem::new(T::SendPageToAgent.text(locale)).on_click(act(
                |_, (page, x, y), cx| {
                    cx.emit(PdfPanelEvent::SendToAgent { page, x, y });
                },
            )),
        )
    }
}

impl PdfPanel {
    /// The sidebar's Notes tab: each note with its page, a click goes there; × removes it, Clear all every one.
    #[allow(
        clippy::too_many_lines,
        reason = "the list, its rows and its two buttons"
    )]
    pub(super) fn notes_list(
        &self,
        narrow: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let hover = theme.bg_hover;
        let locale = spectrum_ui::locale(cx);
        let (send_one, remove) = (T::SendNoteToAgent.text(locale), T::RemoveNote.text(locale));
        let mut notes = self.marks.notes.clone();
        notes.sort_by_key(|n| (n.page, n.y as i32));
        let rows = notes.iter().map(|n| {
            let one = n.clone();
            let (id, target) = (
                n.id.clone(),
                PdfTarget {
                    page: n.page,
                    y: Some((n.y - 36.).max(0.)),
                },
            );
            let page = div()
                .font_family(spectrum_theme::editor_font_family())
                .text_size(px(10.))
                .text_color(theme.text_tertiary)
                .whitespace_nowrap()
                .child(T::PageShort.fill(locale, &[("page", &(n.page + 1))]));
            let words = div()
                .min_w_0()
                .text_size(px(11.5))
                .text_color(theme.text)
                .child(n.text.clone());
            let send = div()
                .id(SharedString::from(format!("pdf-note-agent-{}", n.id)))
                .flex_none()
                .px(px(2.))
                .icon_label(send_one)
                .child(icon(SpectrumIcon::Agent, 11., theme.text_tertiary))
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.stop_propagation();
                    cx.emit(PdfPanelEvent::SendNotesToAgent(vec![one.clone()]));
                }));
            let remove = div()
                .id(SharedString::from(format!("pdf-note-x-{}", n.id)))
                .flex_none()
                .px(px(3.))
                .text_size(px(12.))
                .text_color(theme.text_tertiary)
                .icon_label(remove)
                .child("×")
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.stop_propagation();
                    cx.emit(PdfPanelEvent::RemoveNotes(vec![id.clone()]));
                }));
            div()
                .id(SharedString::from(format!("pdf-note-row-{}", n.id)))
                .flex()
                .gap(px(if narrow { 2. } else { 6. }))
                .px(px(6.))
                .py(px(4.))
                .rounded(px(8.))
                .hover(move |s| s.bg(hover))
                .cursor_pointer()
                // a narrow sidebar gives the words the whole width, under the page and the buttons
                .map(|d| {
                    if narrow {
                        d.flex_col()
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(page.flex_1())
                                    .child(send)
                                    .child(remove),
                            )
                            .child(words.w_full())
                    } else {
                        d.items_start()
                            .child(page.flex_none())
                            .child(words.flex_1())
                            .child(send)
                            .child(remove)
                    }
                })
                .on_click(cx.listener(move |p, _, _, cx| p.go_to(target, cx)))
        });
        let all: Vec<String> = notes.iter().map(|n| n.id.clone()).collect();
        let pill = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .px(px(9.))
                .h(px(22.))
                .flex()
                .items_center()
                .gap(px(4.))
                .rounded_full()
                .border_1()
                .border_color(theme.border)
                .text_size(px(11.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text_secondary)
                .hover(move |s| s.bg(hover))
                .cursor_pointer()
                .whitespace_nowrap()
                .child(label)
        };
        div()
            .id("pdf-notes")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(2.))
            .p(px(6.))
            .when(notes.is_empty(), |d| {
                d.child(
                    div()
                        .p(px(6.))
                        .text_size(px(11.5))
                        .text_color(theme.text_tertiary)
                        .child(tr(cx, T::NoNotes)),
                )
            })
            .children(rows)
            .when(!notes.is_empty(), |d| {
                d.child(
                    div()
                        .mt(px(4.))
                        .flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .child(
                            pill("pdf-notes-agent", tr(cx, T::SendToAgent))
                                .tooltip(tip(tr(cx, T::SendNotesTip)))
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(PdfPanelEvent::SendNotesToAgent(notes.clone()));
                                })),
                        )
                        .child(
                            pill("pdf-notes-clear", tr(cx, T::ClearAll)).on_click(cx.listener(
                                move |_, _, _, cx| {
                                    cx.emit(PdfPanelEvent::ClearNotes(all.clone()));
                                },
                            )),
                        ),
                )
            })
            .into_any_element()
    }

    /// Opens the sidebar on Notes (after a note is added, say).
    pub fn show_notes(&mut self, cx: &mut Context<Self>) {
        self.set_sidebar(true, SidebarTab::Notes, cx);
    }
}
