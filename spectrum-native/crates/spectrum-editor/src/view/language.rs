// the `_wait` task is held to keep the pause running; assigning another cancels it
#![allow(clippy::used_underscore_binding)]

//! What the language servers and the checkers answer through the editor: the hover popover
//! (a diagnostic's message, a citation's entry, a command's docs), the quick-fix menu on an
//! underline (spelling suggestions, grammar fixes, add to a dictionary, ignore a rule), and the
//! requests for Go to definition, Rename and Format. The editor asks with [`LanguageEvent`];
//! whoever runs the servers answers with [`EditorView::show_hover`] and
//! [`EditorView::show_fixes`].

use std::ops::Range;
use std::time::Duration;

use gpui::{AnyElement, Context, EventEmitter, IntoElement, Task, div, prelude::*, px};
use spectrum_theme::{RADIUS_CARD, SpectrumTheme, ToolbarSlot};
use spectrum_ui::{SpectrumIcon, icon};

use super::EditorView;
use crate::{Edit, EditKind, Selection, SelectionSet, Transaction};

/// How long the pointer rests on text before its hover is asked for.
pub const HOVER_DELAY: Duration = Duration::from_millis(450);
const FIX_ROW: f32 = 28.;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LanguageEvent {
    /// The completion list opened or narrowed at `offset`: the server's items are wanted.
    Complete { offset: usize, explicit: bool },
    /// The pointer rests on `offset`.
    Hover { offset: usize },
    /// Go to definition (F12, or ⌘/Ctrl-click) of what is at `offset`.
    Definition { offset: usize },
    /// Find references (⇧F12) of what is at `offset`.
    References { offset: usize },
    /// Rename (F2) what is at `offset`.
    Rename { offset: usize },
    /// The quick fixes for what is underlined at `offset` (right-click, ⌘. / Ctrl+.).
    Fixes { offset: usize },
    /// A quick fix that isn't an edit was picked: its command.
    FixCommand(String),
    /// Format the document (⇧⌥F).
    Format,
    /// A reference library item was picked from the completion list: `key` went in at `at`.
    /// The owner adds its entry to the `.bib` and, when the `.bib` has it under another key,
    /// puts that one in its place.
    LibraryPicked {
        item_key: String,
        key: String,
        at: usize,
    },
}

impl EventEmitter<LanguageEvent> for EditorView {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoverKind {
    Text,
    /// Shown in the editor's font on the code tint.
    Code,
    Error,
    Warning,
    Info,
    Spelling,
    Grammar,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HoverSection {
    pub kind: HoverKind,
    pub text: String,
}

/// What the popover over `range` says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HoverInfo {
    pub range: Range<usize>,
    pub sections: Vec<HoverSection>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FixAction {
    /// Replace the menu's range with this.
    Replace(String),
    /// Replace another range.
    Edit(Range<usize>, String),
    /// Something only the app does (add a word to a dictionary, ignore a rule).
    Command(String),
}

/// What a fix's icon says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FixKind {
    Suggestion,
    Dictionary,
    Ignore,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixItem {
    pub label: String,
    pub kind: FixKind,
    pub action: FixAction,
}

/// The quick-fix menu for the underline over `range`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixMenu {
    pub range: Range<usize>,
    /// The problem, in a line ("“colour” isn’t in the dictionary").
    pub title: String,
    pub items: Vec<FixItem>,
}

#[derive(Default)]
pub(crate) struct LanguageState {
    /// Where the pointer rests, once the hover was asked for.
    asked: Option<usize>,
    hover: Option<HoverInfo>,
    fixes: Option<(FixMenu, usize)>,
    _wait: Option<Task<()>>,
}

impl EditorView {
    /// The pointer moved over the text (`offset`), or off it (`None`).
    pub(crate) fn hover_moved(&mut self, offset: Option<usize>, cx: &mut Context<Self>) {
        let Some(offset) = offset else {
            self.language._wait = None;
            return;
        };
        if let Some(shown) = &self.language.hover {
            if shown.range.contains(&offset) || shown.range.end == offset {
                return;
            }
            self.hide_hover(cx);
        }
        if self.language.asked == Some(offset) {
            return;
        }
        self.language.asked = None;
        let wait = cx.background_executor().timer(HOVER_DELAY);
        self.language._wait = Some(cx.spawn(async move |this, cx| {
            wait.await;
            let _ = this.update(cx, |this, cx| {
                this.language.asked = Some(offset);
                cx.emit(LanguageEvent::Hover { offset });
            });
        }));
    }

    /// Shows the popover, if the pointer still rests in its range.
    pub fn show_hover(&mut self, info: HoverInfo, cx: &mut Context<Self>) {
        let fits = self
            .language
            .asked
            .is_some_and(|at| info.range.contains(&at) || info.range.start == at);
        if fits && !info.sections.is_empty() && self.language.fixes.is_none() {
            self.language.hover = Some(info);
            cx.notify();
        }
    }

    pub fn hover(&self) -> Option<&HoverInfo> {
        self.language.hover.as_ref()
    }

    pub(crate) fn hide_hover(&mut self, cx: &mut Context<Self>) {
        self.language._wait = None;
        self.language.asked = None;
        if self.language.hover.take().is_some() {
            cx.notify();
        }
    }

    /// Shows the quick-fix menu under its range, the first fix selected.
    pub fn show_fixes(&mut self, menu: FixMenu, cx: &mut Context<Self>) {
        self.hide_hover(cx);
        self.close_completions(cx);
        if !menu.items.is_empty() || !menu.title.is_empty() {
            self.language.fixes = Some((menu, 0));
            cx.notify();
        }
    }

    pub fn fixes(&self) -> Option<&FixMenu> {
        self.language.fixes.as_ref().map(|(m, _)| m)
    }

    pub(crate) fn close_fixes(&mut self, cx: &mut Context<Self>) {
        if self.language.fixes.take().is_some() {
            cx.notify();
        }
    }

    /// Escape, a click or a scroll: every popover goes.
    pub(crate) fn close_popovers(&mut self, cx: &mut Context<Self>) {
        self.hide_hover(cx);
        self.close_fixes(cx);
        self.close_completions(cx);
    }

    /// A key while the fix menu shows; `true` when it used it.
    pub(crate) fn fixes_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let Some((menu, selected)) = &mut self.language.fixes else {
            return false;
        };
        let count = menu.items.len().max(1);
        match key {
            "up" => *selected = (*selected + count - 1) % count,
            "down" => *selected = (*selected + 1) % count,
            "enter" | "tab" => {
                let at = *selected;
                self.choose_fix(at, cx);
            }
            "escape" => self.close_fixes(cx),
            _ => return false,
        }
        cx.notify();
        true
    }

    /// Applies the fix at `index`: an edit here, or its command sent on.
    pub fn choose_fix(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some((menu, _)) = self.language.fixes.take() else {
            return;
        };
        let Some(item) = menu.items.get(index) else {
            return;
        };
        let (range, text) = match &item.action {
            FixAction::Replace(text) => (menu.range.clone(), text.clone()),
            FixAction::Edit(range, text) => (range.clone(), text.clone()),
            FixAction::Command(command) => {
                cx.emit(LanguageEvent::FixCommand(command.clone()));
                cx.notify();
                return;
            }
        };
        let range = self.document.read(cx).buffer().clip_range(range);
        let tx = Transaction::new(vec![Edit::new(range.clone(), &text)])
            .with_selections(SelectionSet::cursor(range.start + text.len()))
            .with_kind(EditKind::Other);
        self.edit_own(tx, cx);
        self.document.update(cx, |d, _| d.break_undo_group());
    }

    /// Right-click on the text: the cursor goes there (unless it is in the selection) and the
    /// fixes for any underline there are asked for.
    pub(crate) fn secondary_click(&mut self, offset: usize, cx: &mut Context<Self>) -> bool {
        self.close_popovers(cx);
        if !self.selections.iter().any(|s| s.range().contains(&offset)) {
            self.set_selections(Selection::cursor(offset).into(), cx);
        }
        let underlined = self
            .decorations
            .squiggles
            .iter()
            .any(|s| s.range.start <= offset && offset <= s.range.end);
        if underlined {
            cx.emit(LanguageEvent::Fixes { offset });
        }
        underlined
    }

    pub(crate) fn ask_at_cursor(
        &mut self,
        event: fn(usize) -> LanguageEvent,
        cx: &mut Context<Self>,
    ) {
        self.close_popovers(cx);
        cx.emit(event(self.selections.primary().head));
    }

    /// The hover popover over its range, or the fix menu under its range.
    pub(crate) fn language_popover(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some((menu, selected)) = &self.language.fixes {
            return self.fix_popover(menu, *selected, cx);
        }
        let info = self.language.hover.as_ref()?;
        let frame = self.frame.as_ref()?;
        let caret = self.caret_bounds(info.range.start, cx)?;
        let theme = cx.global::<SpectrumTheme>();
        let width = frame.bounds.size.width;
        let max_w = px(460.).min(width - px(16.));
        let left = (caret.left() - frame.bounds.left())
            .min(width - max_w - px(8.))
            .max(px(8.));
        let line_top = caret.top() - frame.bounds.top();
        let font = frame.look.font.family.clone();
        let sections = info.sections.iter().map(|section| {
            let (glyph, colour) = match section.kind {
                HoverKind::Error => (Some(SpectrumIcon::Logs), theme.red),
                HoverKind::Warning => (Some(SpectrumIcon::Logs), theme.amber),
                HoverKind::Info => (Some(SpectrumIcon::Logs), theme.accent),
                HoverKind::Spelling => (Some(SpectrumIcon::Grammar), theme.red),
                HoverKind::Grammar => (Some(SpectrumIcon::Grammar), theme.accent),
                HoverKind::Text | HoverKind::Code => (None, theme.text_secondary),
            };
            let body = div()
                .flex_1()
                .min_w_0()
                .text_size(px(12.))
                .text_color(if section.kind == HoverKind::Code {
                    theme.text
                } else {
                    theme.text_secondary
                })
                .when(section.kind == HoverKind::Code, |d| {
                    d.font_family(font.clone())
                        .bg(theme.bg_code)
                        .rounded(px(6.))
                        .px(px(6.))
                        .py(px(4.))
                })
                .children(
                    section
                        .text
                        .lines()
                        .map(|l| div().child(l.to_owned()))
                        .collect::<Vec<_>>(),
                );
            div()
                .flex()
                .items_start()
                .gap(px(8.))
                .children(glyph.map(|g| div().pt(px(1.)).child(icon(g, 14., colour))))
                .child(body)
        });
        // above the line when there's room, as the cursor and the text being read are below
        let popover = div()
            .id("hover")
            .occlude()
            .absolute()
            .left(left)
            .max_w(max_w)
            .px(px(12.))
            .py(px(8.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .bg(theme.bg_panel)
            .border_1()
            .border_color(theme.border)
            .rounded(px(RADIUS_CARD))
            .shadow_md()
            .children(sections);
        let popover = if line_top > px(140.) {
            popover.bottom(frame.bounds.size.height - line_top + px(4.))
        } else {
            popover.top(caret.bottom() - frame.bounds.top() + px(4.))
        };
        Some(popover.into_any_element())
    }

    fn fix_popover(
        &self,
        menu: &FixMenu,
        selected: usize,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let frame = self.frame.as_ref()?;
        let caret = self.caret_bounds(menu.range.start, cx)?;
        let theme = cx.global::<SpectrumTheme>().clone();
        let width = frame.bounds.size.width;
        // 280 px, or the pane less its margins; under the word, or over it when it won't fit below
        let menu_w = px(280.).min(width - px(16.));
        let left = (caret.left() - frame.bounds.left())
            .min(width - menu_w - px(8.))
            .max(px(8.));
        #[allow(clippy::cast_precision_loss)]
        let height = px(FIX_ROW * menu.items.len().max(1) as f32 + 40.);
        let below = caret.bottom() - frame.bounds.top() + px(4.);
        let fits_below = below + height <= frame.bounds.size.height;
        let above = frame.bounds.size.height - (caret.top() - frame.bounds.top()) + px(4.);
        let rows = menu.items.iter().enumerate().map(|(ix, item)| {
            let (glyph, slot) = match item.kind {
                FixKind::Suggestion => (SpectrumIcon::Check, ToolbarSlot::Grammar),
                FixKind::Dictionary => (SpectrumIcon::FilePlus, ToolbarSlot::Insert),
                FixKind::Ignore => (SpectrumIcon::Trash, ToolbarSlot::Tools),
            };
            div()
                .id(("fix", ix))
                .h(px(FIX_ROW))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(px(8.))
                .when(ix == selected, |d| {
                    d.bg(theme.toolbar(ToolbarSlot::Grammar).active)
                })
                .hover(|s| s.bg(theme.bg_hover))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| this.choose_fix(ix, cx)))
                .child(icon(glyph, 14., theme.toolbar(slot).fg))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(13.))
                        .text_color(theme.text)
                        .when(item.kind == FixKind::Suggestion, |d| {
                            d.font_weight(gpui::FontWeight::MEDIUM)
                        })
                        .child(item.label.clone()),
                )
        });
        Some(
            div()
                .id("fixes")
                .occlude()
                .absolute()
                .left(left)
                .map(|d| {
                    if fits_below {
                        d.top(below)
                    } else {
                        d.bottom(above)
                    }
                })
                .w(menu_w)
                .p(px(4.))
                .flex()
                .flex_col()
                .bg(theme.bg_panel)
                .border_1()
                .border_color(theme.border)
                .rounded(px(RADIUS_CARD))
                .shadow_md()
                .when(!menu.title.is_empty(), |d| {
                    d.child(
                        div()
                            .px(px(8.))
                            .pt(px(4.))
                            .pb(px(6.))
                            .text_size(px(12.))
                            .text_color(theme.text_tertiary)
                            .child(menu.title.clone()),
                    )
                })
                .when(menu.items.is_empty(), |d| {
                    d.child(
                        div()
                            .px(px(8.))
                            .pb(px(6.))
                            .text_size(px(12.))
                            .text_color(theme.text_secondary)
                            .child(spectrum_ui::tr(
                                cx,
                                spectrum_ui::i18n::editor::Key::NoSuggestions,
                            )),
                    )
                })
                .children(rows)
                .into_any_element(),
        )
    }
}
