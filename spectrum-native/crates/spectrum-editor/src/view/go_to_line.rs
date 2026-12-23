//! Go to line (⌃G): a one-field bar where the find bar sits, as `CodeMirror`'s `gotoLine` panel.
//! `42`, `42:7` (line and column), `+5` / `-5` (from the cursor's line), `50%` (of the document).

use gpui::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    KeyDownEvent, MouseButton, Subscription, Window, div, prelude::*, px,
};
use spectrum_theme::{RADIUS_CARD, SpectrumTheme};
use spectrum_ui::i18n::editor::Key as T;
use spectrum_ui::input::{InputEvent, InputState};
use spectrum_ui::tr;

use super::EditorView;
use super::find_bar::{field, pill};
use crate::SelectionSet;

pub(crate) enum GoToLineEvent {
    Go(String),
    Close,
}

pub(crate) struct GoToLineBar {
    input: Entity<InputState>,
    _subscription: Subscription,
}

impl EventEmitter<GoToLineEvent> for GoToLineBar {}

impl Focusable for GoToLineBar {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }
}

impl GoToLineBar {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = tr(cx, T::LineOrColumn);
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let subscription = cx.subscribe(&input, |_, input, event: &InputEvent, cx| {
            if let InputEvent::PressEnter { .. } = event {
                cx.emit(GoToLineEvent::Go(input.read(cx).value().to_string()));
            }
        });
        Self {
            input,
            _subscription: subscription,
        }
    }

    fn on_key(_: &mut Self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" && !event.keystroke.modifiers.modified() {
            cx.emit(GoToLineEvent::Close);
            cx.stop_propagation();
        }
    }
}

impl Render for GoToLineBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let hint = tr(cx, T::LineOrColumn);
        if self.input.read(cx).presentation().placeholder() != hint {
            self.input
                .update(cx, |i, cx| i.set_placeholder(hint, window, cx));
        }
        div()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .tab_group()
            .on_key_down(cx.listener(Self::on_key))
            .w(px(300.))
            .flex_shrink(1.)
            .min_w_0()
            .p(px(8.))
            .flex()
            .items_center()
            .gap(px(6.))
            .bg(theme.bg_panel)
            .border_1()
            .border_color(theme.border)
            .rounded(px(RADIUS_CARD))
            .shadow_md()
            .child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .text_size(px(12.))
                    .text_color(theme.text_secondary)
                    .child(tr(cx, T::GoToLine)),
            )
            .child(field(&self.input, &theme))
            .child(
                pill("go-to-line", tr(cx, T::Go), &theme).on_click(cx.listener(
                    |this, _, _, cx| {
                        cx.emit(GoToLineEvent::Go(this.input.read(cx).value().to_string()));
                    },
                )),
            )
    }
}

/// `CodeMirror`'s reading of the field: the 0-based line and, when given, the 0-based column;
/// `None` when it isn't one of its forms. Lines past either end are clamped.
pub(crate) fn parse_line(
    text: &str,
    current: usize,
    lines: usize,
) -> Option<(usize, Option<usize>)> {
    let text = text.trim();
    let (text, percent) = text.strip_suffix('%').map_or((text, false), |t| (t, true));
    let (text, column) = match text.split_once(':') {
        Some((line, column)) => (line, Some(column.parse::<usize>().ok()?)),
        None => (text, None),
    };
    let (sign, digits) = match text.as_bytes().first() {
        Some(b'+') => (1, &text[1..]),
        Some(b'-') => (-1, &text[1..]),
        _ => (0, text),
    };
    if digits.is_empty() && column.is_none() {
        return None;
    }
    let n = if digits.is_empty() {
        None
    } else {
        Some(digits.parse::<usize>().ok()?)
    };
    let last = lines.max(1) - 1;
    let line = match (n, sign, percent) {
        (None, _, _) => current,
        (Some(n), 0, true) => {
            // ponytail: f64 is exact for any line count a text file has
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            #[allow(clippy::cast_sign_loss)]
            let at = ((n as f64 / 100.0) * lines as f64).round() as usize;
            at.saturating_sub(1)
        }
        (Some(n), 0, false) => n.saturating_sub(1),
        (Some(n), 1, _) => current + n,
        (Some(n), _, _) => current.saturating_sub(n),
    };
    Some((line.min(last), column.map(|c| c.saturating_sub(1))))
}

impl EditorView {
    /// ⌃G: opens the go-to-line bar, or focuses it.
    pub fn ask_for_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((bar, _)) = &self.go_to_line {
            window.focus(&bar.focus_handle(cx), cx);
            return;
        }
        let bar = cx.new(|cx| GoToLineBar::new(window, cx));
        let subscription = cx.subscribe_in(&bar, window, |this, _, event, window, cx| {
            if let GoToLineEvent::Go(text) = event {
                let buffer = this.document.read(cx).buffer();
                let current = buffer.offset_to_point(this.selections.primary().head).line;
                let Some((line, column)) = parse_line(text, current, buffer.len_lines()) else {
                    return;
                };
                let range = buffer.line_range(line);
                let at = column.map_or(range.start, |c| (range.start + c).min(range.end));
                let at = buffer.clip(at);
                this.set_selections(SelectionSet::cursor(at), cx);
            }
            this.go_to_line = None;
            window.focus(&this.focus_handle(cx), cx);
            cx.notify();
        });
        window.focus(&bar.focus_handle(cx), cx);
        self.go_to_line = Some((bar, subscription));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::parse_line;

    #[test]
    fn codemirrors_forms() {
        assert_eq!(parse_line("42", 0, 100), Some((41, None)));
        assert_eq!(parse_line("42:7", 0, 100), Some((41, Some(6))));
        assert_eq!(parse_line("+5", 10, 100), Some((15, None)));
        assert_eq!(parse_line("-20", 10, 100), Some((0, None)));
        assert_eq!(parse_line("50%", 0, 200), Some((99, None)));
        assert_eq!(parse_line("999", 0, 100), Some((99, None)));
        assert_eq!(parse_line(":3", 4, 100), Some((4, Some(2))));
        assert_eq!(parse_line("abc", 0, 100), None);
        assert_eq!(parse_line("", 0, 100), None);
    }
}
