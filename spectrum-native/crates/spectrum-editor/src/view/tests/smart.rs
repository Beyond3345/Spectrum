//! Smart typing and snippets through the keys, in a window.

use super::*;
use crate::TypingSettings;

#[gpui::test]
fn maths_and_brackets_pair_and_step_over(cx: &mut TestAppContext) {
    let (view, cx) = editor("", cx);
    cx.simulate_input("Let $x");
    assert_eq!(text(&view, cx), "Let $x$");
    cx.simulate_input("$ and \\frac{");
    assert_eq!(text(&view, cx), "Let $x$ and \\frac{}");
    cx.simulate_input("1}");
    // the closer it added is stepped over, not doubled
    assert_eq!(text(&view, cx), "Let $x$ and \\frac{1}");
    assert_eq!(spans(&view, cx), [(20, 20)]);
    cx.simulate_input(" \\(");
    assert_eq!(text(&view, cx), "Let $x$ and \\frac{1} \\(\\)");
    cx.simulate_keystrokes("backspace");
    assert_eq!(text(&view, cx), "Let $x$ and \\frac{1} \\");
    // one key, one undo step: the pair goes with it
    cx.simulate_input("(");
    cx.dispatch_action(Undo);
    assert_eq!(text(&view, cx), "Let $x$ and \\frac{1} \\");
}

/// editor-07
#[gpui::test]
fn every_cursor_steps_over_its_own_closer(cx: &mut TestAppContext) {
    let (view, cx) = editor("a \nb x", cx);
    let cursors = |at: &[usize]| {
        let all = at.iter().map(|p| Selection::cursor(*p)).collect();
        SelectionSet::new(all, 1)
    };
    let two = cursors(&[2, 5]);
    cx.update(|_, cx| view.update(cx, |v, cx| v.set_selections(two, cx)));
    // the second cursor is before a letter, where a bracket brings no closer
    cx.simulate_input("(");
    assert_eq!(text(&view, cx), "a ()\nb (x");
    cx.simulate_input("y)");
    assert_eq!(text(&view, cx), "a (y)\nb (y)x");

    let (view, cx) = editor("a \nb ", cx);
    let two = cursors(&[2, 5]);
    cx.update(|_, cx| view.update(cx, |v, cx| v.set_selections(two, cx)));
    cx.simulate_input("(x)");
    assert_eq!(text(&view, cx), "a (x)\nb (x)");
    assert_eq!(spans(&view, cx), [(5, 5), (11, 11)]);
}

#[gpui::test]
fn a_selection_is_wrapped(cx: &mut TestAppContext) {
    let (view, cx) = editor("x^2 here", cx);
    cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            v.set_selections(Selection::new(0, 3).into(), cx);
        });
    });
    cx.simulate_input("$");
    assert_eq!(text(&view, cx), "$x^2$ here");
    assert_eq!(spans(&view, cx), [(1, 4)]);
    cx.simulate_input("(");
    assert_eq!(text(&view, cx), "$(x^2)$ here");
}

#[gpui::test]
fn return_carries_an_item_on_and_ends_the_list(cx: &mut TestAppContext) {
    let start = "\\begin{itemize}\n  \\item One\n\\end{itemize}";
    let (view, cx) = editor(start, cx);
    set_cursor(&view, cx, start.find("One").unwrap() + 3);
    cx.simulate_keystrokes("enter");
    cx.simulate_input("Two");
    cx.simulate_keystrokes("enter enter");
    assert_eq!(
        text(&view, cx),
        "\\begin{itemize}\n  \\item One\n  \\item Two\n  \n\\end{itemize}"
    );
    // with the setting off, Return only keeps the indent
    cx.update(|_, cx| {
        cx.set_global(TypingSettings {
            continue_lists: false,
            ..TypingSettings::default()
        });
    });
    set_cursor(&view, cx, start.find("One").unwrap() + 3);
    cx.simulate_keystrokes("enter");
    assert!(text(&view, cx).starts_with("\\begin{itemize}\n  \\item One\n  \n"));
}

#[gpui::test]
fn markdown_and_typst_lists(cx: &mut TestAppContext) {
    let (view, cx) = editor_in("- [x] one", Some(Language::Markdown), cx);
    set_cursor(&view, cx, 9);
    cx.simulate_keystrokes("enter");
    assert_eq!(text(&view, cx), "- [x] one\n- [ ] ");
    // Markdown's $ is money: no pair
    cx.simulate_input("$5");
    assert_eq!(text(&view, cx), "- [x] one\n- [ ] $5");
}

#[gpui::test]
fn a_snippet_expands_on_tab_and_tab_walks_its_fields(cx: &mut TestAppContext) {
    let (view, cx) = editor("  thm", cx);
    set_cursor(&view, cx, 5);
    cx.simulate_keystrokes("tab");
    let expanded = "  \\begin{theorem}\n      Statement\n  \\end{theorem}\n  \\begin{proof}\n      \n  \\end{proof}";
    assert_eq!(text(&view, cx), expanded);
    // the expansion is one undo step
    cx.dispatch_action(Undo);
    assert_eq!(text(&view, cx), "  thm");
    set_cursor(&view, cx, 5);
    cx.simulate_keystrokes("tab");
    let statement = expanded.find("Statement").unwrap();
    assert_eq!(spans(&view, cx), [(statement, statement + 9)]);
    cx.simulate_input("Every set is small.");
    cx.simulate_keystrokes("tab");
    let body = text(&view, cx).find("\\begin{proof}\n      ").unwrap() + 20;
    assert_eq!(spans(&view, cx), [(body, body)]);
    // the snippet has ended: Tab indents again
    cx.simulate_keystrokes("tab");
    assert!(text(&view, cx).contains("\\begin{proof}\n        \n"));
}

#[gpui::test]
fn a_field_used_twice_is_typed_in_both_places(cx: &mut TestAppContext) {
    let (view, cx) = editor("env", cx);
    cx.update(|_, cx| {
        cx.set_global(TypingSettings {
            snippets: vec![crate::UserSnippet {
                id: "e".into(),
                name: "Environment".into(),
                trigger: "env".into(),
                kinds: vec![Language::Latex],
                body: "\\begin{${1:name}}\n    ${0}\n\\end{${1}}".into(),
            }]
            .into(),
            ..TypingSettings::default()
        });
    });
    set_cursor(&view, cx, 3);
    cx.simulate_keystrokes("tab");
    assert_eq!(spans(&view, cx).len(), 2);
    cx.simulate_input("proof");
    assert_eq!(text(&view, cx), "\\begin{proof}\n    \n\\end{proof}");
    cx.simulate_keystrokes("tab");
    assert_eq!(spans(&view, cx), [(18, 18)]);
}

#[gpui::test]
fn return_after_begin_adds_the_end(cx: &mut TestAppContext) {
    let start = "  \\begin{proof}";
    let (view, cx) = editor(start, cx);
    set_cursor(&view, cx, start.len());
    cx.simulate_keystrokes("enter");
    cx.simulate_input("Done.");
    assert_eq!(
        text(&view, cx),
        "  \\begin{proof}\n      Done.\n  \\end{proof}"
    );
}

#[gpui::test]
fn escape_then_tab_leaves_the_editor_instead_of_indenting(cx: &mut TestAppContext) {
    let (view, cx) = editor("a", cx);
    cx.simulate_keystrokes("escape tab");
    assert_eq!(text(&view, cx), "a", "no indent");
    // one Tab only: back in the editor Tab indents again
    cx.update(|window, cx| window.focus(&view.read(cx).focus_handle.clone(), cx));
    cx.simulate_keystrokes("tab");
    assert_ne!(text(&view, cx), "a");
}

/// editor-11: a letter with a separate accent is part of its word.
#[gpui::test]
fn word_moves_keep_accents_with_their_letters(cx: &mut TestAppContext) {
    let (view, cx) = editor("a cafe\u{301}s 👨‍👩‍👧 b", cx);
    let (word, emoji) = (2..9, 10..28);
    let double_click = |cx: &mut VisualTestContext, offset| {
        cx.read(|cx| {
            super::super::movement::word_at(view.read(cx).document.read(cx).buffer(), offset)
        })
    };
    // on the accent's own letter, beside it, and in the middle of the family
    for offset in [2, 5, 8] {
        assert_eq!(double_click(cx, offset), word, "{offset}");
    }
    assert_eq!(double_click(cx, 10), emoji);
    set_cursor(&view, cx, 2);
    cx.dispatch_action(MoveWordRight);
    assert_eq!(spans(&view, cx), [(9, 9)]);
    cx.dispatch_action(DeleteWordLeft);
    assert_eq!(text(&view, cx), "a  👨‍👩‍👧 b");
}

#[gpui::test]
fn snippet_fields_that_touch_keep_to_themselves(cx: &mut TestAppContext) {
    let (view, cx) = editor("", cx);
    cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            assert!(v.insert_snippet_body("${1}${2};${3}", 0..0, cx));
        });
    });
    cx.simulate_input("ab");
    cx.simulate_keystrokes("tab");
    assert_eq!(spans(&view, cx), [(2, 2)], "nothing of the first field");
    cx.simulate_input("cd");
    assert_eq!(text(&view, cx), "abcd;");
    cx.simulate_keystrokes("shift-tab");
    assert_eq!(spans(&view, cx), [(0, 2)], "without the second's text");
}
