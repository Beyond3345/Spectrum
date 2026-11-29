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
