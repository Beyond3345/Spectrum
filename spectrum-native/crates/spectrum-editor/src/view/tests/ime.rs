//! Input methods through GPUI's own `ElementInputHandler`, as the platform drives it: Pinyin and
//! Cantonese compositions (with a candidate selected inside them), characters outside the Basic
//! Multilingual Plane, emoji, the accent popover and a composition at two cursors.

// a list of one range is what these compare against
#![allow(clippy::single_range_in_vec_init)]

use gpui::{Bounds, ElementInputHandler, InputHandler};

use super::*;

/// Runs `f` with the view's input handler, as the platform would get it after a paint.
fn platform(
    view: &Entity<EditorView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut ElementInputHandler<EditorView>, &mut gpui::Window, &mut gpui::App),
) {
    let view = view.clone();
    cx.update(|window, cx| {
        let mut handler = ElementInputHandler::new(Bounds::default(), view);
        f(&mut handler, window, cx);
    });
    cx.run_until_parked();
}

fn marked(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Option<Range<usize>> {
    let mut range = None;
    platform(view, cx, |h, w, cx| range = h.marked_text_range(w, cx));
    range
}

#[gpui::test]
fn pinyin_composes_then_commits_as_one_undo_step(cx: &mut TestAppContext) {
    let (view, cx) = editor("我说", cx);
    set_cursor(&view, cx, "我".len());
    cx.simulate_input("x");
    platform(&view, cx, |h, w, cx| {
        for (typed, end) in [("n", 1), ("ni", 2), ("ni h", 4), ("ni hao", 6)] {
            h.replace_and_mark_text_in_range(None, typed, Some(end..end), w, cx);
        }
    });
    assert_eq!(text(&view, cx), "我xni hao说");
    // UTF-16 throughout: 我 and x are one unit each
    assert_eq!(marked(&view, cx), Some(2..8));
    assert_eq!(
        cx.read(|cx| view.read(cx).marked_ranges().to_vec()),
        [4..10]
    );
    platform(&view, cx, |h, w, cx| {
        h.replace_text_in_range(None, "你好", w, cx);
    });
    assert_eq!(text(&view, cx), "我x你好说");
    assert_eq!(marked(&view, cx), None);
    assert_eq!(spans(&view, cx), [(10, 10)]);
    // the typed x is its own step; the composition is one
    cx.dispatch_action(Undo);
    assert_eq!(text(&view, cx), "我x说");
    cx.dispatch_action(Undo);
    assert_eq!(text(&view, cx), "我说");
    cx.dispatch_action(Redo);
    cx.dispatch_action(Redo);
    assert_eq!(text(&view, cx), "我x你好说");
}

#[gpui::test]
fn cantonese_with_a_candidate_selected_and_astral_characters(cx: &mut TestAppContext) {
    let (view, cx) = editor("", cx);
    // Jyutping, then the input method shows its candidate as marked text with part selected
    platform(&view, cx, |h, w, cx| {
        h.replace_and_mark_text_in_range(None, "ding", Some(4..4), w, cx);
        h.replace_and_mark_text_in_range(None, "𨋢 ding", Some(0..2), w, cx);
    });
    // 𨋢 (lift, U+282E2) is two UTF-16 units and four bytes
    assert_eq!(marked(&view, cx), Some(0..7));
    assert_eq!(spans(&view, cx), [(0, 4)]);
    let mut selected = None;
    platform(&view, cx, |h, w, cx| {
        selected = h.selected_text_range(false, w, cx);
    });
    assert_eq!(selected.map(|s| s.range), Some(0..2));
    platform(&view, cx, |h, w, cx| {
        h.replace_text_in_range(None, "𨋢", w, cx);
        // the next word, committed by the platform with the range it means
        h.replace_and_mark_text_in_range(Some(2..2), "keoi", None, w, cx);
        h.replace_text_in_range(Some(2..6), "佢哋", w, cx);
        h.unmark_text(w, cx);
    });
    assert_eq!(text(&view, cx), "𨋢佢哋");
    let mut adjusted = None;
    let mut got = None;
    platform(&view, cx, |h, w, cx| {
        // a range that starts inside the surrogate pair is widened to the whole character
        got = h.text_for_range(1..3, &mut adjusted, w, cx);
    });
    assert_eq!(adjusted, Some(0..3));
    assert_eq!(got.as_deref(), Some("𨋢佢"));
    cx.dispatch_action(Undo);
    assert_eq!(text(&view, cx), "𨋢");
}

#[gpui::test]
fn a_cancelled_composition_leaves_nothing(cx: &mut TestAppContext) {
    let (view, cx) = editor("ab", cx);
    set_cursor(&view, cx, 1);
    platform(&view, cx, |h, w, cx| {
        h.replace_and_mark_text_in_range(None, "nei", None, w, cx);
        h.replace_and_mark_text_in_range(None, "", None, w, cx);
    });
    assert_eq!(text(&view, cx), "ab");
    assert_eq!(marked(&view, cx), None);
    assert_eq!(spans(&view, cx), [(1, 1)]);
}

#[gpui::test]
fn emoji_and_the_accent_popover(cx: &mut TestAppContext) {
    let (view, cx) = editor("ok ", cx);
    set_cursor(&view, cx, 3);
    platform(&view, cx, |h, w, cx| {
        h.replace_text_in_range(None, "👍🏽", w, cx);
    });
    assert_eq!(text(&view, cx), "ok 👍🏽");
    let mut length = None;
    platform(&view, cx, |h, w, cx| length = h.text_length_utf16(w, cx));
    assert_eq!(length, Some(7));
    // press and hold e: the popover replaces the e it typed with é
    cx.simulate_input("cafe");
    platform(&view, cx, |h, w, cx| {
        h.replace_text_in_range(Some(10..11), "é", w, cx);
    });
    assert_eq!(text(&view, cx), "ok 👍🏽café");
    assert_eq!(spans(&view, cx), [(16, 16)]);
}

#[gpui::test]
fn a_composition_at_two_cursors(cx: &mut TestAppContext) {
    let (view, cx) = editor("a\nb", cx);
    cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            let cursors = vec![Selection::cursor(1), Selection::cursor(3)];
            v.set_selections(SelectionSet::new(cursors, 0), cx);
        });
    });
    platform(&view, cx, |h, w, cx| {
        h.replace_and_mark_text_in_range(None, "s", Some(1..1), w, cx);
        h.replace_and_mark_text_in_range(None, "si", Some(2..2), w, cx);
    });
    assert_eq!(text(&view, cx), "asi\nbsi");
    assert_eq!(
        cx.read(|cx| view.read(cx).marked_ranges().to_vec()),
        [1..3, 5..7]
    );
    platform(&view, cx, |h, w, cx| {
        h.replace_text_in_range(None, "是", w, cx);
    });
    assert_eq!(text(&view, cx), "a是\nb是");
    assert_eq!(spans(&view, cx), [(4, 4), (9, 9)]);
    cx.dispatch_action(Undo);
    assert_eq!(text(&view, cx), "a\nb");
}

#[gpui::test]
fn the_candidate_window_sits_under_the_composition(cx: &mut TestAppContext) {
    let (view, cx) = editor("one\ntwo", cx);
    set_cursor(&view, cx, 6);
    platform(&view, cx, |h, w, cx| {
        h.replace_and_mark_text_in_range(None, "nei", None, w, cx);
    });
    let caret = at(&view, cx, 6);
    let mut bounds = None;
    platform(&view, cx, |h, w, cx| {
        bounds = h.bounds_for_range(6..9, w, cx);
    });
    let bounds = bounds.expect("on screen");
    assert!(
        bounds.origin.x > px(20.) && bounds.origin.y > px(10.),
        "{bounds:?}"
    );
    assert!((bounds.origin.x - caret.x).abs() < px(2.));
    let cell = cx.read(|cx| view.read(cx).frame.as_ref().unwrap().look.cell);
    assert!((bounds.size.width - cell * 3.).abs() < px(1.), "{bounds:?}");
    let line_height = cx.read(|cx| view.read(cx).frame.as_ref().unwrap().look.line_height);
    assert_eq!(bounds.size.height, line_height);
}

#[gpui::test]
fn smart_typing_waits_for_a_composition_to_end(cx: &mut TestAppContext) {
    let (view, cx) = editor("Let ", cx);
    set_cursor(&view, cx, 4);
    // a full-width input method composing a bracket or a dollar sign: typed as committed
    platform(&view, cx, |h, w, cx| {
        h.replace_and_mark_text_in_range(None, "$", None, w, cx);
        h.replace_text_in_range(None, "$", w, cx);
    });
    assert_eq!(text(&view, cx), "Let $");
    assert_eq!(spans(&view, cx), [(5, 5)]);
    // the same key typed, not composed, pairs (a blank line first ends that maths)
    cx.simulate_keystrokes("enter enter");
    cx.simulate_input("Then $");
    assert!(text(&view, cx).ends_with("Then $$"), "{}", text(&view, cx));
}

/// editor-08: the find field taking the focus, or Undo, leaves the letters composed so far as text.
#[gpui::test]
fn leaving_or_undoing_ends_a_composition(cx: &mut TestAppContext) {
    let (view, cx) = editor("", cx);
    // the focus moves only in the window in front
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let compose = |cx: &mut VisualTestContext| {
        platform(&view, cx, |h, w, cx| {
            h.replace_and_mark_text_in_range(None, "ni", Some(2..2), w, cx);
        });
    };
    compose(cx);
    let other = cx.update(|_, cx| cx.focus_handle());
    cx.update(|window, cx| window.focus(&other, cx));
    cx.run_until_parked();
    assert_eq!(marked(&view, cx), None);
    cx.update(|window, cx| {
        let editor = view.read(cx).focus_handle.clone();
        window.focus(&editor, cx);
    });
    cx.simulate_input("x");
    assert_eq!(text(&view, cx), "nix", "nothing composed is replaced");
    cx.dispatch_action(Undo);
    assert_eq!(text(&view, cx), "ni", "typing is a step of its own again");

    compose(cx);
    cx.dispatch_action(Undo);
    assert_eq!((text(&view, cx), marked(&view, cx)), ("ni".into(), None));
    cx.simulate_input("a");
    cx.dispatch_action(Undo);
    assert_eq!(text(&view, cx), "ni", "what is typed next is its own step");

    // a paste in the middle of one is no part of it
    compose(cx);
    cx.update(|_, cx| cx.write_to_clipboard(gpui::ClipboardItem::new_string("!".into())));
    cx.dispatch_action(Paste);
    assert_eq!((text(&view, cx), marked(&view, cx)), ("nini!".into(), None));
    cx.dispatch_action(Undo);
    assert_eq!(text(&view, cx), "nini");
}
