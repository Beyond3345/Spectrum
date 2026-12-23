//! Vim and Emacs keys through a real window's key dispatch: the interceptor takes them before the
//! key bindings and the input handler.

use super::*;
use crate::{KeyMode, VimMode};

fn keys_on(mode: KeyMode, cx: &mut VisualTestContext) {
    cx.update(|_, cx| cx.set_global(mode));
}

fn mode(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Option<VimMode> {
    cx.read(|cx| view.read(cx).vim_mode())
}

#[gpui::test]
fn vim_edits_through_the_editors_commands(cx: &mut TestAppContext) {
    let (view, cx) = editor("one two\nthree four", cx);
    keys_on(KeyMode::Vim, cx);
    cx.simulate_keystrokes("j");
    assert_eq!(
        text(&view, cx),
        "one two\nthree four",
        "j moves, it doesn't type"
    );
    assert_eq!(spans(&view, cx), [(8, 8)]);
    assert_eq!(mode(&view, cx), Some(VimMode::Normal));
    assert!(cx.read(|cx| view.read(cx).block_cursor()));
    cx.simulate_keystrokes("k d w");
    assert_eq!(text(&view, cx), "two\nthree four");
    cx.simulate_keystrokes("c w");
    assert_eq!(mode(&view, cx), Some(VimMode::Insert));
    cx.simulate_input("2");
    cx.simulate_keystrokes("escape");
    assert_eq!(text(&view, cx), "2\nthree four");
    assert_eq!(mode(&view, cx), Some(VimMode::Normal));
    cx.simulate_keystrokes("u");
    assert_eq!(
        text(&view, cx),
        "two\nthree four",
        "the change is one undo step"
    );
    cx.simulate_keystrokes("j shift-v d p");
    assert_eq!(text(&view, cx), "two\nthree four");
    cx.simulate_keystrokes("g g $");
    assert_eq!(spans(&view, cx), [(2, 2)]);
    // :w asks the app to save; here there is no app, and nothing breaks
    cx.simulate_keystrokes(": w enter");
    assert_eq!(mode(&view, cx), Some(VimMode::Normal));
    keys_on(KeyMode::Standard, cx);
    cx.simulate_input("x");
    assert_eq!(mode(&view, cx), None, "the standard keys again");
    assert_eq!(text(&view, cx), "twxo\nthree four");
}

#[gpui::test]
fn emacs_moves_kills_and_yanks(cx: &mut TestAppContext) {
    let (view, cx) = editor("hello world\nnext", cx);
    keys_on(KeyMode::Emacs, cx);
    cx.simulate_keystrokes("ctrl-e");
    assert_eq!(spans(&view, cx), [(11, 11)]);
    cx.simulate_keystrokes("ctrl-a alt-f");
    assert_eq!(spans(&view, cx), [(5, 5)]);
    cx.simulate_keystrokes("ctrl-k ctrl-k");
    assert_eq!(
        text(&view, cx),
        "hellonext",
        "the second C-k takes the line break"
    );
    cx.simulate_keystrokes("ctrl-y");
    assert_eq!(
        text(&view, cx),
        "hello world\nnext",
        "the kills joined on the clipboard"
    );
    cx.simulate_keystrokes("alt-shift-, ctrl-space ctrl-f ctrl-f ctrl-w");
    assert_eq!(text(&view, cx), "llo world\nnext");
    cx.simulate_keystrokes("ctrl-/");
    assert_eq!(text(&view, cx), "hello world\nnext");
    cx.simulate_keystrokes("alt-shift-, ctrl-n ctrl-a ctrl-t");
    assert_eq!(text(&view, cx), "hello world\nnext");
    cx.simulate_keystrokes("ctrl-f ctrl-t");
    assert_eq!(text(&view, cx), "hello world\nenxt");
    cx.simulate_keystrokes("ctrl-a alt-u");
    assert_eq!(text(&view, cx), "hello world\nENXT");
    cx.simulate_keystrokes("ctrl-x h");
    assert_eq!(spans(&view, cx), [(0, 16)]);
}

/// The Mac's own editing keys, as 2.8's `CodeMirror` had them.
#[cfg(target_os = "macos")]
#[gpui::test]
fn standard_mode_has_the_macs_editing_keys(cx: &mut TestAppContext) {
    let (view, cx) = editor("hello world\n  next line\nend", cx);
    cx.update(|_, cx| cx.write_to_clipboard(gpui::ClipboardItem::new_string("mine".into())));
    cx.simulate_keystrokes("ctrl-f ctrl-f ctrl-b ctrl-n ctrl-p ctrl-d");
    assert_eq!(text(&view, cx), "hllo world\n  next line\nend");
    cx.simulate_keystrokes("ctrl-f ctrl-h ctrl-t");
    assert_eq!(text(&view, cx), "lho world\n  next line\nend");
    cx.simulate_keystrokes("cmd-backspace");
    assert_eq!(text(&view, cx), "o world\n  next line\nend");
    cx.simulate_keystrokes("ctrl-k ctrl-k");
    assert_eq!(
        text(&view, cx),
        "  next line\nend",
        "the rest of the line, then its line break"
    );
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert_eq!(copied.as_deref(), Some("mine"), "what was copied stays");
    // the indent goes too, and at a line's start the break before it
    cx.simulate_keystrokes("alt-right cmd-backspace");
    assert_eq!(text(&view, cx), " line\nend");
    cx.simulate_keystrokes("cmd-end ctrl-a cmd-backspace");
    assert_eq!(text(&view, cx), " lineend");
    cx.simulate_keystrokes("cmd-home cmd-delete");
    assert_eq!(text(&view, cx), "");
    cx.simulate_input("one two");
    cx.simulate_keystrokes("ctrl-alt-h ctrl-o");
    assert_eq!(text(&view, cx), "one \n");
    assert_eq!(
        spans(&view, cx),
        [(4, 4)],
        "the cursor stays before the break"
    );
    cx.simulate_keystrokes("ctrl-l");
    assert_eq!(spans(&view, cx), [(0, 5)]);
    cx.simulate_keystrokes("ctrl-l ctrl-v");
    assert_eq!(spans(&view, cx), [(5, 5)]);
    cx.simulate_keystrokes("ctrl-up ctrl-shift-f ctrl-shift-n");
    assert_eq!(spans(&view, cx), [(0, 5)]);
}

/// Each cursor deletes and swaps for itself.
#[cfg(target_os = "macos")]
#[gpui::test]
fn the_macs_keys_work_at_every_cursor(cx: &mut TestAppContext) {
    let (view, cx) = editor("abcd\nefgh", cx);
    cx.simulate_keystrokes("ctrl-f cmd-alt-down ctrl-t");
    assert_eq!(text(&view, cx), "bacd\nfegh");
    cx.simulate_keystrokes("ctrl-k");
    assert_eq!(text(&view, cx), "ba\nfe");
    cx.simulate_keystrokes("cmd-backspace");
    assert_eq!(text(&view, cx), "\n");
    assert_eq!(spans(&view, cx), [(0, 0), (1, 1)]);
}

/// Vim and Emacs keep their own keys: none of the Mac's reach through them.
#[cfg(target_os = "macos")]
#[gpui::test]
fn the_macs_keys_are_for_standard_mode_alone(cx: &mut TestAppContext) {
    let (view, cx) = editor("one two\nthree", cx);
    for mode in [KeyMode::Vim, KeyMode::Emacs] {
        keys_on(mode, cx);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.simulate_keystrokes("w cmd-backspace cmd-delete ctrl-alt-h");
        if mode == KeyMode::Vim {
            cx.simulate_keystrokes("i ctrl-k ctrl-o");
        }
        let left = text(&view, cx).replacen('w', "", usize::from(mode == KeyMode::Emacs));
        assert!(left.len() == 13, "{mode:?}: {left}");
    }
}

/// editor-03, through the window's keys.
#[gpui::test]
fn vim_find_on_an_empty_line_does_nothing(cx: &mut TestAppContext) {
    let (view, cx) = editor("one\n\ntwo", cx);
    keys_on(KeyMode::Vim, cx);
    cx.simulate_keystrokes("j f x");
    assert_eq!(spans(&view, cx), [(4, 4)]);
}

/// editor-05: a cut in Visual mode, then any Vim key.
#[gpui::test]
fn vim_goes_on_from_the_real_cursor_after_a_cut_in_visual(cx: &mut TestAppContext) {
    let (view, cx) = editor("one\ntwo three", cx);
    keys_on(KeyMode::Vim, cx);
    cx.simulate_keystrokes("j w v $");
    cx.dispatch_action(Cut);
    let left = text(&view, cx);
    assert!(left.starts_with("one\ntwo ") && left.len() < 13, "{left}");
    cx.simulate_keystrokes("k");
    let len = text(&view, cx).len();
    assert!(spans(&view, cx).iter().all(|s| s.0 <= len && s.1 <= len));
}

/// editor-05: a click elsewhere in Visual mode, then `d`.
#[gpui::test]
fn vim_deletes_nothing_the_user_no_longer_sees_selected(cx: &mut TestAppContext) {
    let (view, cx) = editor("alpha beta\ngamma delta", cx);
    keys_on(KeyMode::Vim, cx);
    cx.simulate_keystrokes("v e");
    assert_eq!(spans(&view, cx), [(0, 5)]);
    let there = at(&view, cx, 17);
    cx.simulate_click(there, Modifiers::default());
    assert_eq!(spans(&view, cx), [(17, 17)], "the click moved the cursor");
    cx.simulate_keystrokes("d");
    assert!(
        text(&view, cx).starts_with("alpha beta"),
        "`d` deleted the old selection: {:?}",
        text(&view, cx)
    );
}

/// editor-05: text selected with the mouse is Visual mode, at once and for the next key.
#[gpui::test]
fn vim_takes_a_mouse_selection_as_visual(cx: &mut TestAppContext) {
    let (view, cx) = editor("alpha beta\ngamma delta", cx);
    keys_on(KeyMode::Vim, cx);
    cx.simulate_keystrokes("j");
    let (from, to) = (at(&view, cx, 0), at(&view, cx, 6));
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    assert_eq!(spans(&view, cx), [(0, 6)]);
    assert_eq!(mode(&view, cx), Some(VimMode::Visual));
    cx.simulate_keystrokes("d");
    assert_eq!(text(&view, cx), "beta\ngamma delta");
    // Vim's undo leaves a cursor, not the selection
    cx.simulate_keystrokes("u");
    assert_eq!(text(&view, cx), "alpha beta\ngamma delta");
    assert_eq!(spans(&view, cx), [(0, 0)]);
    assert_eq!(mode(&view, cx), Some(VimMode::Normal));
}
