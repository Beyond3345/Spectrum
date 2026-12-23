//! 2.8's line and selection commands from its shortcut table.

use super::*;
use crate::view::actions::{
    AddCursorBelow, Bold, DeleteLines, DuplicateLinesDown, DuplicateLinesUp, Emphasis,
    GoToMatchingBracket, IndentLines, MoveLinesDown, MoveLinesUp, OutdentLines, SelectAllMatches,
    SelectNextMatch, ToggleComment,
};

fn select(view: &Entity<EditorView>, cx: &mut VisualTestContext, anchor: usize, head: usize) {
    cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            v.set_selections(Selection::new(anchor, head).into(), cx);
        });
    });
}

#[gpui::test]
fn lines_move_duplicate_and_go(cx: &mut TestAppContext) {
    let (view, cx) = editor("one\ntwo\nthree", cx);
    set_cursor(&view, cx, 5);
    cx.dispatch_action(MoveLinesUp);
    assert_eq!(text(&view, cx), "two\none\nthree");
    assert_eq!(spans(&view, cx), [(1, 1)], "the cursor goes with its line");
    cx.dispatch_action(MoveLinesUp);
    assert_eq!(text(&view, cx), "two\none\nthree", "the first line stays");
    cx.dispatch_action(MoveLinesDown);
    cx.dispatch_action(MoveLinesDown);
    assert_eq!(text(&view, cx), "one\nthree\ntwo");
    assert_eq!(spans(&view, cx), [(11, 11)]);
    cx.dispatch_action(Undo);
    cx.dispatch_action(Undo);
    assert_eq!(text(&view, cx), "two\none\nthree");

    set_cursor(&view, cx, 4);
    cx.dispatch_action(DuplicateLinesDown);
    assert_eq!(text(&view, cx), "two\none\none\nthree");
    assert_eq!(spans(&view, cx), [(8, 8)], "on the copy below");
    cx.dispatch_action(DuplicateLinesUp);
    assert_eq!(text(&view, cx), "two\none\none\none\nthree");
    assert_eq!(spans(&view, cx), [(8, 8)], "on the copy above");

    cx.dispatch_action(DeleteLines);
    assert_eq!(text(&view, cx), "two\none\none\nthree");
    let end = text(&view, cx).len();
    set_cursor(&view, cx, end);
    cx.dispatch_action(DeleteLines);
    assert_eq!(
        text(&view, cx),
        "two\none\none",
        "the last line takes the break before it"
    );
}

#[gpui::test]
fn comments_follow_the_language(cx: &mut TestAppContext) {
    let (view, cx) = editor("  a\n\n  b\nc", cx);
    select(&view, cx, 0, 8);
    cx.dispatch_action(ToggleComment);
    assert_eq!(
        text(&view, cx),
        "  % a\n\n  % b\nc",
        "blank lines stay; the least indent"
    );
    cx.dispatch_action(ToggleComment);
    assert_eq!(text(&view, cx), "  a\n\n  b\nc");

    let (view, cx) = editor_in("x\n", Some(Language::Typst), cx);
    cx.dispatch_action(ToggleComment);
    assert_eq!(text(&view, cx), "// x\n");
    let (view, cx) = editor_in("# Title", Some(Language::Markdown), cx);
    cx.dispatch_action(ToggleComment);
    assert_eq!(text(&view, cx), "<!-- # Title -->");
    cx.dispatch_action(ToggleComment);
    assert_eq!(text(&view, cx), "# Title");
}

#[gpui::test]
fn wrapping_and_indenting(cx: &mut TestAppContext) {
    let (view, cx) = editor("big word", cx);
    select(&view, cx, 4, 8);
    cx.dispatch_action(Bold);
    assert_eq!(text(&view, cx), "big \\textbf{word}");
    assert_eq!(spans(&view, cx), [(12, 16)], "the text stays selected");
    set_cursor(&view, cx, 0);
    cx.dispatch_action(Emphasis);
    assert_eq!(text(&view, cx), "\\emph{}big \\textbf{word}");
    assert_eq!(spans(&view, cx), [(6, 6)]);
    cx.dispatch_action(IndentLines);
    assert_eq!(text(&view, cx), "    \\emph{}big \\textbf{word}");
    cx.dispatch_action(OutdentLines);
    assert_eq!(text(&view, cx), "\\emph{}big \\textbf{word}");
}

#[gpui::test]
fn matches_cursors_and_brackets(cx: &mut TestAppContext) {
    let (view, cx) = editor("cat dog cat\ncat {x}", cx);
    set_cursor(&view, cx, 1);
    cx.dispatch_action(SelectNextMatch);
    assert_eq!(spans(&view, cx), [(0, 3)], "the word first");
    cx.dispatch_action(SelectNextMatch);
    assert_eq!(spans(&view, cx), [(0, 3), (8, 11)]);
    cx.dispatch_action(SelectAllMatches);
    assert_eq!(spans(&view, cx), [(0, 3), (8, 11), (12, 15)]);

    set_cursor(&view, cx, 1);
    cx.dispatch_action(AddCursorBelow);
    assert_eq!(spans(&view, cx), [(1, 1), (13, 13)]);

    set_cursor(&view, cx, 16);
    cx.dispatch_action(GoToMatchingBracket);
    assert_eq!(spans(&view, cx), [(18, 18)]);
    cx.dispatch_action(GoToMatchingBracket);
    assert_eq!(spans(&view, cx), [(16, 16)]);
}

/// The table binds its defaults: ⌘/ (Ctrl+/) comments a line, ⌘B (Ctrl+B) bolds.
#[gpui::test]
fn the_table_binds_its_keys(cx: &mut TestAppContext) {
    let (view, cx) = editor("x", cx);
    #[cfg(target_os = "macos")]
    cx.simulate_keystrokes("cmd-/ cmd-a cmd-b");
    #[cfg(not(target_os = "macos"))]
    cx.simulate_keystrokes("ctrl-/ ctrl-a ctrl-b");
    assert_eq!(text(&view, cx), "\\textbf{% x}");
}

/// Settings' shortcuts replace the defaults: a moved key answers at its new place only, and a
/// removed one not at all.
#[gpui::test]
fn a_changed_shortcut_replaces_the_default(cx: &mut TestAppContext) {
    let (view, cx) = editor("x", cx);
    let overrides = std::collections::BTreeMap::from([
        ("bold".to_owned(), "Mod-u".to_owned()),
        ("comment".to_owned(), String::new()),
    ]);
    cx.update(|_, cx| crate::keymap::bind_shortcuts(&overrides, cx));
    #[cfg(target_os = "macos")]
    cx.simulate_keystrokes("cmd-/ cmd-b cmd-u");
    #[cfg(not(target_os = "macos"))]
    cx.simulate_keystrokes("ctrl-/ ctrl-b ctrl-u");
    assert_eq!(text(&view, cx), "\\textbf{}x");
}

/// editor-06
#[gpui::test]
fn a_whole_line_moved_to_the_end_keeps_its_selection_in_the_text(cx: &mut TestAppContext) {
    let (view, cx) = editor("a\nb\nc", cx);
    select(&view, cx, 2, 4);
    cx.dispatch_action(MoveLinesDown);
    assert_eq!(text(&view, cx), "a\nc\nb");
    let len = text(&view, cx).len();
    assert!(
        spans(&view, cx).iter().all(|s| s.0 <= len && s.1 <= len),
        "{:?} in a text of {len}",
        spans(&view, cx)
    );
}

/// editor-06: the crash that follows.
#[gpui::test]
fn select_next_after_moving_the_last_line_works(cx: &mut TestAppContext) {
    let (view, cx) = editor("a\nb\nc", cx);
    select(&view, cx, 2, 4);
    cx.dispatch_action(MoveLinesDown);
    cx.dispatch_action(SelectNextMatch);
    assert_eq!(text(&view, cx), "a\nc\nb");
}

/// editor-06: text inserted with Windows line ends.
#[gpui::test]
fn text_with_crlf_leaves_the_cursor_at_its_end(cx: &mut TestAppContext) {
    let (view, cx) = editor("", cx);
    cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            v.insert_at_cursor(
                "one\r\ntwo\r\n",
                crate::insert::InsertLayout::Inline,
                None,
                cx,
            )
        });
    });
    assert_eq!(text(&view, cx), "one\ntwo\n");
    assert_eq!(spans(&view, cx), [(8, 8)]);
}

/// editor-06: a snippet's fields are where they stand in the text.
#[gpui::test]
fn a_snippet_with_crlf_selects_its_fields(cx: &mut TestAppContext) {
    let (view, cx) = editor("", cx);
    cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            assert!(v.insert_snippet_body("one\r\n${1:two}\r\n", 0..0, cx));
        });
    });
    assert_eq!(text(&view, cx), "one\ntwo\n");
    assert_eq!(spans(&view, cx), [(4, 7)]);
}

#[gpui::test]
fn the_next_match_goes_on_past_the_ones_selected(cx: &mut TestAppContext) {
    let (view, cx) = editor("cat cat cat cat", cx);
    // the first and the last are selected already
    let two = vec![Selection::new(0, 3), Selection::new(12, 15)];
    cx.update(|_, cx| {
        view.update(cx, |v, cx| v.set_selections(SelectionSet::new(two, 1), cx));
    });
    cx.dispatch_action(SelectNextMatch);
    assert_eq!(spans(&view, cx), [(0, 3), (4, 7), (12, 15)]);
    cx.dispatch_action(SelectNextMatch);
    cx.dispatch_action(SelectNextMatch);
    assert_eq!(spans(&view, cx), [(0, 3), (4, 7), (8, 11), (12, 15)]);
}
