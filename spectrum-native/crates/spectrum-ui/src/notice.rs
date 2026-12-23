//! Toasts from `UserNotice`, the error shape every crate shares.

use crate::tr;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::ButtonVariant;
use gpui_kit::component::notification::{Notification, NotificationType};
use gpui_kit::{App, Window};
use spectrum_core::UserNotice;
use spectrum_i18n::ui::Key;

/// How a notice reads: a problem, or news that something worked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Info,
    Success,
    Error,
}

/// The notice's message line: its detail, then what to do about it.
pub fn notice_message(notice: &UserNotice) -> String {
    match &notice.action {
        Some(action) if !notice.detail.is_empty() => format!("{} {action}", notice.detail),
        Some(action) => action.clone(),
        None => notice.detail.clone(),
    }
}

/// The notice shown last: a toast can't be read back, so tests of what the app says read this.
pub struct LastNotice(pub UserNotice, pub Tone);

impl gpui_kit::Global for LastNotice {}

/// Shows `notice` as a toast in `window`.
pub fn show_notice(window: &mut Window, cx: &mut App, notice: &UserNotice, tone: Tone) {
    cx.set_global(LastNotice(notice.clone(), tone));
    let kind = match tone {
        Tone::Info => NotificationType::Info,
        Tone::Success => NotificationType::Success,
        Tone::Error => NotificationType::Error,
    };
    let note = Notification::new()
        .title(notice.title.clone())
        .message(notice_message(notice))
        .with_type(kind);
    window.push_notification(note, cx);
}

/// A toast saying what was just done (deleted, moved), with Undo, which runs `on_undo` and closes it. It hides itself
/// after a while like any other toast.
pub fn show_undo(
    window: &mut Window,
    cx: &mut App,
    message: impl Into<gpui_kit::SharedString>,
    on_undo: impl Fn(&mut Window, &mut App) + 'static,
) {
    let undo = tr(cx, Key::Undo);
    show_action(window, cx, message, undo, on_undo);
}

/// A toast with one action button (Undo, Name it), which runs `on_action` and closes it; it hides itself.
pub fn show_action(
    window: &mut Window,
    cx: &mut App,
    message: impl Into<gpui_kit::SharedString>,
    label: &'static str,
    on_undo: impl Fn(&mut Window, &mut App) + 'static,
) {
    use gpui_kit::component::button::{Button, ButtonVariants as _};
    let on_undo = std::rc::Rc::new(on_undo);
    let note = Notification::new()
        .message(message)
        .with_type(NotificationType::Info)
        .action(move |_, _, cx| {
            let on_undo = on_undo.clone();
            Button::new("undo")
                .label(label)
                .ghost()
                .on_click(cx.listener(move |note, _, window, cx| {
                    on_undo(window, cx);
                    note.dismiss(window, cx);
                }))
        })
        // an action turns hiding off; a deleted to-do's Undo shouldn't stay up for ever
        .autohide(true);
    window.push_notification(note, cx);
}

/// Asks before something the user may regret (a move to the Bin): a title that is the question, a
/// line on what happens, Cancel and a red `ok` button.
pub fn confirm(
    window: &mut Window,
    cx: &mut App,
    title: String,
    message: String,
    ok: String,
    on_ok: impl Fn(&mut Window, &mut App) + 'static,
) {
    question(window, cx, title, message, ok, true, move |yes, w, cx| {
        if yes {
            on_ok(w, cx);
        }
    });
}

/// Asks before something that loses nothing (linking a project, moving a copy): as [`confirm`], with
/// the plain primary `ok` button.
pub fn ask(
    window: &mut Window,
    cx: &mut App,
    title: String,
    message: String,
    ok: String,
    on_ok: impl Fn(&mut Window, &mut App) + 'static,
) {
    question(window, cx, title, message, ok, false, move |yes, w, cx| {
        if yes {
            on_ok(w, cx);
        }
    });
}

/// [`confirm`] (`danger`) or [`ask`] for a caller that waits for the answer: `on_answer` hears a no too,
/// from Cancel or Escape.
pub fn question(
    window: &mut Window,
    cx: &mut App,
    title: String,
    message: String,
    ok: String,
    danger: bool,
    on_answer: impl Fn(bool, &mut Window, &mut App) + 'static,
) {
    let variant = if danger {
        ButtonVariant::Danger
    } else {
        ButtonVariant::Primary
    };
    let on_answer = std::rc::Rc::new(on_answer);
    let cancel = tr(cx, Key::Cancel);
    window.open_alert_dialog(cx, move |dialog, _, _| {
        let (yes, no) = (on_answer.clone(), on_answer.clone());
        dialog
            .confirm()
            .title(title.clone())
            .description(message.clone())
            .ok_text(ok.clone())
            .ok_variant(variant)
            .cancel_text(cancel)
            .on_ok(move |_, window, cx| {
                yes(true, window, cx);
                true
            })
            .on_cancel(move |_, window, cx| {
                no(false, window, cx);
                true
            })
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_joins_detail_and_action() {
        let n = UserNotice::new("Couldn't rename", "main.tex is open elsewhere.");
        assert_eq!(notice_message(&n), "main.tex is open elsewhere.");
        let n = n.with_action("Close it and try again.");
        assert_eq!(
            notice_message(&n),
            "main.tex is open elsewhere. Close it and try again."
        );
        assert_eq!(
            notice_message(&UserNotice::new("t", "").with_action("Do it.")),
            "Do it."
        );
    }
}
