//! The Assistant's review keys (AX3; 2.8's `ReviewChangesSheet` with `HunkReview`'s keys): while its
//! changes are shown in the editor, a bar above the message box takes focus (Tab, or a click) and
//! answers J and K (next and previous change), A (accept), R (reject), E (accept, then edit it in
//! the text) and Escape (back to the editor). The workspace acts on the editor's blocks.

use gpui_kit::{
    Context, FontWeight, IntoElement, KeyDownEvent, ParentElement, Styled, Window, div, prelude::*,
    px,
};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::key_tag;

use super::{AssistantEvent, AssistantPanel};

/// A review key, for the workspace to act on in the editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewKey {
    Next,
    Previous,
    Accept,
    Reject,
    Edit,
    /// Escape: the review lets go and the editor takes focus again.
    Close,
}

/// 2.8's keys: J K A R E, Escape; nothing with a modifier.
pub(crate) fn review_key(event: &KeyDownEvent) -> Option<ReviewKey> {
    if event.keystroke.modifiers.modified() {
        return None;
    }
    Some(match event.keystroke.key.as_str() {
        "j" | "down" => ReviewKey::Next,
        "k" | "up" => ReviewKey::Previous,
        "a" => ReviewKey::Accept,
        "r" => ReviewKey::Reject,
        "e" => ReviewKey::Edit,
        "escape" => ReviewKey::Close,
        _ => return None,
    })
}

impl AssistantPanel {
    /// How many of its changes the editor shows now (the workspace keeps it current).
    pub fn set_changes(&mut self, changes: usize, cx: &mut Context<Self>) {
        if self.changes != changes {
            self.changes = changes;
            cx.notify();
        }
    }

    /// Puts focus on the review bar, when there are changes to review.
    pub fn focus_review(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.changes > 0 {
            window.focus(&self.review_focus, cx);
        }
    }

    pub fn review_has_focus(&self, window: &Window) -> bool {
        self.review_focus.is_focused(window)
    }

    fn on_review_key(_: &mut Self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(key) = review_key(event) {
            cx.emit(AssistantEvent::Review(key));
            cx.stop_propagation();
        }
    }

    pub(super) fn review_bar(
        &self,
        theme: &SpectrumTheme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        (self.changes > 0).then(|| {
            let focused = self.review_focus.is_focused(window);
            let n = self.changes;
            let keys = |k: &'static str, what: &'static str| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(key_tag(theme, k))
                    .child(what)
            };
            div()
                .id("assistant-review")
                .track_focus(&self.review_focus)
                .tab_index(0)
                .key_context("AssistantReview")
                .on_key_down(cx.listener(Self::on_review_key))
                .on_click(cx.listener(|this, _, window, cx| {
                    window.focus(&this.review_focus, cx);
                    cx.notify();
                }))
                .role(gpui_kit::Role::Group)
                .aria_label(format!(
                    "Review the Assistant’s changes: J and K move, A accepts, R rejects, E edits, Escape goes back to the text. {n} shown."
                ))
                .mx(px(8.))
                .mt(px(6.))
                .px(px(8.))
                .py(px(5.))
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(px(10.))
                .gap_y(px(4.))
                .rounded(px(spectrum_theme::RADIUS_CONTROL))
                .border_1()
                .border_color(if focused {
                    theme.accent
                } else {
                    theme.border
                })
                .bg(if focused {
                    theme.bg_selected
                } else {
                    theme.bg_subtle
                })
                .cursor_pointer()
                .text_size(px(11.))
                .text_color(theme.text_secondary)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(if n == 1 {
                            "1 change to review".to_owned()
                        } else {
                            format!("{n} changes to review")
                        }),
                )
                .child(keys("J K", "move"))
                .child(keys("A", "accept"))
                .child(keys("R", "reject"))
                .child(keys("E", "edit"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::Keystroke;

    fn key(text: &'static str) -> KeyDownEvent {
        KeyDownEvent {
            keystroke: Keystroke::parse(text).unwrap(),
            is_held: false,
            prefer_character_input: false,
        }
    }

    #[test]
    fn the_keys_are_2_8s() {
        let pairs = [
            ("j", Some(ReviewKey::Next)),
            ("k", Some(ReviewKey::Previous)),
            ("down", Some(ReviewKey::Next)),
            ("a", Some(ReviewKey::Accept)),
            ("r", Some(ReviewKey::Reject)),
            ("e", Some(ReviewKey::Edit)),
            ("escape", Some(ReviewKey::Close)),
            ("x", None),
            ("cmd-a", None),
            ("ctrl-r", None),
        ];
        for (text, want) in pairs {
            assert_eq!(review_key(&key(text)), want, "{text}");
        }
    }
}
