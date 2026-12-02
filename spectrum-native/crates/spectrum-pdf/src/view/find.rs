//! Find in the PDF (⌘F): a slim bar over the top of the pages. Every match is marked as you type
//! (a moment after typing stops), Enter and Shift+Enter step through them, Escape closes it.

use super::PdfPanel;
use super::toolbar::tool_button;
use crate::nav::MAX_MATCHES;
use crate::text::PageBox;
use gpui_kit::{
    AnyElement, Context, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Styled, Subscription, Task, Window, div, prelude::*, px, svg,
};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::i18n::pdf::Key as T;
use spectrum_ui::input::{Input, InputEvent, InputState};
use spectrum_ui::{tr, tr_fill};
use std::time::Duration;

gpui_kit::actions!(pdf, [CloseFind]);

pub(super) struct Find {
    input: Entity<InputState>,
    /// What the matches are of.
    query: String,
    pub(super) matches: Vec<Vec<PageBox>>,
    pub(super) current: usize,
    searching: bool,
    task: Task<()>,
    _subscription: Subscription,
}

impl PdfPanel {
    /// Opens Find, or picks its words again when it is open.
    pub fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.find.is_none() {
            let hint = tr(cx, T::FindInPdf);
            let input = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
            let subscription = cx.subscribe_in(
                &input,
                window,
                |this, _, event: &InputEvent, _window, cx| match event {
                    InputEvent::Change => this.search_soon(Duration::from_millis(200), cx),
                    InputEvent::PressEnter { shift, .. } => {
                        this.step_match(if *shift { -1 } else { 1 }, cx);
                    }
                    _ => {}
                },
            );
            self.find = Some(Find {
                input,
                query: String::new(),
                matches: Vec::new(),
                current: 0,
                searching: false,
                task: Task::ready(()),
                _subscription: subscription,
            });
        }
        if let Some(find) = &self.find {
            find.input.update(cx, |input, cx| {
                input.focus(window, cx);
                input.select_all(window, cx);
            });
        }
        cx.notify();
    }

    /// How many matches Find marks, while it is open.
    pub fn find_count(&self) -> Option<usize> {
        self.find.as_ref().map(|f| f.matches.len())
    }

    pub(super) fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find = None;
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    /// Searches the PDF showing after `pause`; a newer search drops this one.
    pub(super) fn search_soon(&mut self, pause: Duration, cx: &mut Context<Self>) {
        let (Ok(engine), Some(doc)) = (&self.engine, &self.shown) else {
            return;
        };
        let Some(find) = &mut self.find else { return };
        let query = find.input.read(cx).value().trim().to_owned();
        if query.is_empty() {
            find.query.clear();
            find.matches.clear();
            find.searching = false;
            find.task = Task::ready(());
            cx.notify();
            return;
        }
        find.searching = true;
        let (engine, id) = (engine.clone(), doc.id);
        find.task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(pause).await;
            let found = engine.search(id, query.clone()).await.unwrap_or_default();
            let _ = this.update(cx, |panel, cx| {
                if panel.shown.as_ref().is_none_or(|d| d.id != id) {
                    return;
                }
                if let Some(find) = &mut panel.find {
                    let same = find.query == query;
                    find.query = query;
                    find.matches = found;
                    find.searching = false;
                    // a reload keeps the match being read; new words start at the first
                    if !same || find.current >= find.matches.len() {
                        find.current = 0;
                    }
                }
                panel.show_match(cx);
            });
        });
        cx.notify();
    }

    fn step_match(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(find) = &mut self.find else { return };
        let count = find.matches.len();
        if count == 0 {
            return;
        }
        find.current = (find.current.cast_signed() + by)
            .rem_euclid(count.cast_signed())
            .cast_unsigned();
        self.show_match(cx);
    }

    /// Scrolls the current match into view when it isn't.
    fn show_match(&mut self, cx: &mut Context<Self>) {
        let Some(first) = self
            .find
            .as_ref()
            .and_then(|f| f.matches.get(f.current))
            .and_then(|m| m.first().copied())
        else {
            cx.notify();
            return;
        };
        self.reveal(first, cx);
    }

    pub(super) fn find_bar(
        &self,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let find = self.find.as_ref()?;
        // the language changed while Find is open: the field's hint follows it
        let hint = tr(cx, T::FindInPdf);
        if find.input.read(cx).presentation().placeholder() != hint {
            find.input
                .update(cx, |i, cx| i.set_placeholder(hint, window, cx));
        }
        let count = find.matches.len();
        let label = if find.searching {
            tr(cx, T::Searching).to_owned()
        } else if find.query.is_empty() {
            String::new()
        } else if count == 0 {
            tr(cx, T::NoMatches).to_owned()
        } else {
            let key = if count >= MAX_MATCHES {
                T::FindCountMore
            } else {
                T::FindCount
            };
            tr_fill(
                cx,
                key,
                &[("active", &(find.current + 1)), ("total", &count)],
            )
        };
        let weak = cx.entity().downgrade();
        let step = move |by: isize| {
            let weak = weak.clone();
            move |_: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut gpui_kit::App| {
                let _ = weak.update(cx, |p, cx| p.step_match(by, cx));
            }
        };
        let close = cx.entity().downgrade();
        Some(
            div()
                .absolute()
                .top(px(8.))
                .left(px(8.))
                .right(px(8.))
                .flex()
                .justify_center()
                .child(
                    div()
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                        .key_context("PdfFind")
                        .on_action(cx.listener(|this, _: &CloseFind, window, cx| {
                            this.close_find(window, cx);
                        }))
                        .w_full()
                        .max_w(px(420.))
                        .h(px(34.))
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .rounded(px(12.))
                        .bg(theme.bg_panel)
                        .border_1()
                        .border_color(theme.border)
                        .shadow_md()
                        .text_size(px(12.))
                        .child(
                            svg()
                                .path("icons/ui/search.svg")
                                .flex_none()
                                .size(px(14.))
                                .text_color(theme.text_tertiary),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(40.))
                                .child(Input::new(&find.input).appearance(false)),
                        )
                        .child(
                            div()
                                .flex_none()
                                .whitespace_nowrap()
                                .text_color(theme.text_secondary)
                                .child(label),
                        )
                        .child(tool_button(
                            "pdf-find-previous",
                            "icons/chevron-up.svg",
                            tr(cx, T::PreviousMatch),
                            theme,
                            step(-1),
                        ))
                        .child(tool_button(
                            "pdf-find-next",
                            "icons/ui/chevron-down.svg",
                            tr(cx, T::NextMatch),
                            theme,
                            step(1),
                        ))
                        .child(tool_button(
                            "pdf-find-close",
                            "icons/x.svg",
                            tr(cx, T::CloseFind),
                            theme,
                            move |_, window, cx| {
                                let _ = close.update(cx, |p, cx| p.close_find(window, cx));
                            },
                        )),
                )
                .into_any_element(),
        )
    }
}
