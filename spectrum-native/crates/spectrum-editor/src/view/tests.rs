//! The view in a headless window (GPUI's test platform: every character 0.6 em wide, so a
//! 13 px font has 7.8 px cells on both systems).

use gpui::{
    AppContext as _, ClipboardItem, Entity, EntityInputHandler as _, Modifiers, MouseButton,
    ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, WindowAppearance, point, px, size,
};
use spectrum_theme::{ColourStyle, SpectrumTheme, ThemeMode};

use super::actions::{
    Copy, Cut, DeleteWordLeft, Fold, MoveToEnd, MoveWordRight, Paste, Redo, SelectWordLeft, Undo,
    Unfold,
};
use super::*;
use crate::layout::SHAPED_LINE_CAP;
use crate::{Language, Selection};

mod find;
mod hunks;
mod ime;
mod language;
mod lines;
mod marks;
mod modal;
mod smart;

const NESTED: &str = "\\begin{document}\n\\begin{enumerate}\n  \\item Find the domain.\n  \\begin{align*}\n    x &= 1\n  \\end{align*}\n\\end{enumerate}\n\\end{document}\n";

fn editor<'a>(
    text: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<EditorView>, &'a mut VisualTestContext) {
    editor_in(text, Some(Language::Latex), cx)
}

fn editor_in<'a>(
    text: &str,
    language: Option<Language>,
    cx: &'a mut TestAppContext,
) -> (Entity<EditorView>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        cx.set_global(SpectrumTheme::new(
            ThemeMode::Light,
            ColourStyle::Spectrum,
            WindowAppearance::Light,
        ));
        crate::init(cx);
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        let document = cx.new(|cx| SharedDocument::new(text, language, cx));
        let view = EditorView::new(document, window, cx);
        window.focus(&view.focus_handle, cx);
        view
    });
    cx.simulate_resize(size(px(600.), px(400.)));
    cx.run_until_parked();
    (view, cx)
}

fn text(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> String {
    cx.read(|cx| view.read(cx).document.read(cx).buffer().text())
}

fn spans(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<(usize, usize)> {
    cx.read(|cx| {
        view.read(cx)
            .selections
            .iter()
            .map(|s| (s.anchor, s.head))
            .collect()
    })
}

fn set_cursor(view: &Entity<EditorView>, cx: &mut VisualTestContext, offset: usize) {
    cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            v.set_selections(SelectionSet::cursor(offset), cx);
        });
    });
    cx.run_until_parked();
}

/// The middle of the caret a cursor at `offset` would show: where to click to put one there.
fn at(view: &Entity<EditorView>, cx: &mut VisualTestContext, offset: usize) -> gpui::Point<Pixels> {
    cx.read(|cx| view.read(cx).caret_bounds(offset, cx))
        .map(|caret| caret.origin + point(px(1.), caret.size.height / 2.))
        .expect("the offset is on screen")
}

fn first_line(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> usize {
    cx.read(|cx| view.read(cx).frame.as_ref().map(|f| f.lines[0].line))
        .unwrap_or(0)
}

#[gpui::test]
fn typing_deleting_and_undo(cx: &mut TestAppContext) {
    let (view, cx) = editor("", cx);
    cx.simulate_input("ab");
    cx.simulate_keystrokes("enter");
    cx.simulate_input("c");
    assert_eq!(text(&view, cx), "ab\nc");
    assert_eq!(spans(&view, cx), [(4, 4)]);
    cx.simulate_keystrokes("backspace backspace");
    assert_eq!(text(&view, cx), "ab");
    cx.simulate_keystrokes("left delete");
    assert_eq!(text(&view, cx), "a");
    cx.dispatch_action(Undo);
    cx.dispatch_action(Undo);
    assert_eq!(text(&view, cx), "ab\nc");
    cx.dispatch_action(Redo);
    assert_eq!(text(&view, cx), "ab");
}

#[gpui::test]
fn arrows_cross_lines_and_keep_their_column(cx: &mut TestAppContext) {
    let (view, cx) = editor("abcdef\nxy\n1234567", cx);
    set_cursor(&view, cx, 5);
    cx.simulate_keystrokes("down");
    // the short line clips the column; the next line gets it back
    assert_eq!(spans(&view, cx), [(9, 9)]);
    cx.simulate_keystrokes("down");
    assert_eq!(spans(&view, cx), [(15, 15)]);
    cx.simulate_keystrokes("up up");
    assert_eq!(spans(&view, cx), [(5, 5)]);
    cx.simulate_keystrokes("end right");
    assert_eq!(spans(&view, cx), [(7, 7)]);
    cx.simulate_keystrokes("shift-right shift-right");
    assert_eq!(spans(&view, cx), [(7, 9)]);
    // an arrow collapses a selection to its edge
    cx.simulate_keystrokes("left");
    assert_eq!(spans(&view, cx), [(7, 7)]);
    cx.dispatch_action(MoveToEnd);
    assert_eq!(spans(&view, cx), [(17, 17)]);
    cx.dispatch_action(SelectWordLeft);
    assert_eq!(spans(&view, cx), [(17, 10)]);
}

#[gpui::test]
fn home_goes_to_the_indent_then_the_margin(cx: &mut TestAppContext) {
    let (view, cx) = editor("    \\item one", cx);
    set_cursor(&view, cx, 9);
    cx.simulate_keystrokes("home");
    assert_eq!(spans(&view, cx), [(4, 4)]);
    cx.simulate_keystrokes("home");
    assert_eq!(spans(&view, cx), [(0, 0)]);
    cx.simulate_keystrokes("home");
    assert_eq!(spans(&view, cx), [(4, 4)]);
    cx.dispatch_action(MoveWordRight);
    assert_eq!(spans(&view, cx), [(5, 5)]);
}

#[gpui::test]
fn long_lines_wrap_under_their_indent(cx: &mut TestAppContext) {
    let words = "word ".repeat(40);
    let (view, cx) = editor(&format!("  {words}\nnext"), cx);
    let (rows, hang, cell, wrap) = cx.read(|cx| {
        let frame = view.read(cx).frame.clone().unwrap();
        let layout = &frame.lines[0].layout;
        (
            layout.rows.len(),
            layout.rows[1].x,
            frame.look.cell,
            frame.look.wrap_width,
        )
    });
    assert!(rows >= 3, "{rows} rows");
    // 2.8's hanging indent: the line's own two columns and four more
    assert_eq!(hang, cell * 6.);
    let per_row = cx.read(|cx| {
        let frame = view.read(cx).frame.clone().unwrap();
        frame.lines[0].layout.row_columns(0)
    });
    assert!(cell * per_row.len() <= wrap);
    assert_eq!(per_row.start, 0);
    // rows break between words
    assert!(per_row.end % 5 == 2, "{per_row:?}");
    // the second line sits below every row of the first
    let (first, second) = (at(&view, cx, 0), at(&view, cx, 2 + words.len() + 1));
    let line_height = cx.read(|cx| view.read(cx).frame.as_ref().unwrap().look.line_height);
    assert_eq!(second.y - first.y, line_height * rows);

    // Down moves by row, End stops at the row's end, and stays on the row
    set_cursor(&view, cx, 4);
    cx.simulate_keystrokes("down");
    let down = spans(&view, cx)[0].1;
    assert!(down >= per_row.end && down < per_row.end * 2, "{down}");
    cx.simulate_keystrokes("up end");
    assert_eq!(spans(&view, cx), [(per_row.end - 1, per_row.end - 1)]);
}

#[gpui::test]
fn formulas_wrap_between_terms(cx: &mut TestAppContext) {
    // nothing here is a break point by Unicode's rules, so every wrap is one of 2.8's
    let formula = "alpha=beta+gamma\\cdot2".repeat(10);
    let (view, cx) = editor(&formula, cx);
    let ends: Vec<usize> = cx.read(|cx| {
        let frame = view.read(cx).frame.clone().unwrap();
        let layout = &frame.lines[0].layout;
        (0..layout.rows.len() - 1)
            .map(|row| layout.row_columns(row).end)
            .collect()
    });
    assert_ne!(ends, Vec::<usize>::new());
    for end in ends {
        let (before, after) = formula.split_at(end);
        assert!(
            before.ends_with(['=', '+']) || after.starts_with("\\cdot"),
            "broke at {before:?} | {after:?}"
        );
    }
}

#[gpui::test]
fn clicks_place_and_extend_selections(cx: &mut TestAppContext) {
    let (view, cx) = editor("\\emph{word} two\nsecond line", cx);
    let click = |cx: &mut VisualTestContext, offset, modifiers, count| {
        let position = at(&view, cx, offset);
        cx.simulate_event(gpui::MouseDownEvent {
            position,
            modifiers,
            button: MouseButton::Left,
            click_count: count,
            first_mouse: false,
        });
        cx.simulate_mouse_up(position, MouseButton::Left, modifiers);
    };
    click(cx, 8, Modifiers::none(), 1);
    assert_eq!(spans(&view, cx), [(8, 8)]);
    click(cx, 13, Modifiers::shift(), 1);
    assert_eq!(spans(&view, cx), [(8, 13)]);
    click(cx, 8, Modifiers::none(), 2);
    assert_eq!(spans(&view, cx), [(6, 10)]);
    click(cx, 8, Modifiers::none(), 3);
    assert_eq!(spans(&view, cx), [(0, 16)]);
    // Alt-click adds a cursor (2.8)
    click(cx, 20, Modifiers::alt(), 1);
    assert_eq!(spans(&view, cx), [(0, 16), (20, 20)]);
    cx.simulate_input("X");
    assert_eq!(text(&view, cx), "XsecoXnd line");
    cx.simulate_keystrokes("escape");
    assert_eq!(spans(&view, cx).len(), 1);

    // a drag selects from the press to the pointer
    let (from, to) = (at(&view, cx, 2), at(&view, cx, 9));
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    assert_eq!(spans(&view, cx), [(2, 9)]);
}

#[gpui::test]
fn the_gutter_selects_lines_folds_and_jumps_between_scope_ends(cx: &mut TestAppContext) {
    let (view, cx) = editor(NESTED, cx);
    let (gutter, line_height, top) = cx.read(|cx| {
        let frame = view.read(cx).frame.clone().unwrap();
        (frame.gutter, frame.look.line_height, frame.lines[0].y)
    });
    let row = |line: usize| top + line_height * line + line_height / 2.;
    let click = |cx: &mut VisualTestContext, x, line| {
        cx.simulate_click(point(x, row(line)), Modifiers::none());
    };
    // the deepest line has three bars
    assert_eq!(gutter.level_at(gutter.bars.0 + px(1.)), Some(1));
    assert_eq!(
        gutter.level_at(gutter.bars.0 + gutter.bar_pitch * 2.),
        Some(3)
    );
    assert_eq!(gutter.level_at(gutter.number_right), None);

    // a line number selects its line
    click(cx, gutter.number_right - px(4.), 2);
    assert_eq!(spans(&view, cx), [(35, 60)]);

    // the second bar on line 4 is enumerate's: its opening line, then its closing line
    click(cx, gutter.bars.0 + gutter.bar_pitch + px(1.), 4);
    assert_eq!(spans(&view, cx), [(17, 17)]);
    click(cx, gutter.bars.0 + gutter.bar_pitch + px(1.), 4);
    let closing = NESTED.find("\\end{enumerate}").unwrap();
    assert_eq!(spans(&view, cx), [(closing, closing)]);

    // the chevron on align*'s first line folds it: its body goes, \end{align*} stays
    click(cx, (gutter.chevron.0 + gutter.chevron.1) / 2., 3);
    let shown: Vec<usize> = cx.read(|cx| {
        let frame = view.read(cx).frame.clone().unwrap();
        frame.lines.iter().map(|l| l.line).collect()
    });
    assert_eq!(shown, [0, 1, 2, 3, 5, 6, 7, 8]);
    assert!(cx.read(|cx| view.read(cx).is_folded(3)));
    // a cursor sent inside opens it again
    set_cursor(&view, cx, NESTED.find("x &=").unwrap());
    assert!(!cx.read(|cx| view.read(cx).is_folded(3)));

    // the keys: fold the innermost scope around the cursor, and open it
    cx.dispatch_action(Fold);
    assert!(cx.read(|cx| view.read(cx).is_folded(3)));
    assert_eq!(spans(&view, cx), [(76, 76)]);
    cx.dispatch_action(Unfold);
    assert!(!cx.read(|cx| view.read(cx).is_folded(3)));
}

#[gpui::test]
fn indenting_new_lines_and_backspace_in_the_indent(cx: &mut TestAppContext) {
    let (view, cx) = editor("  one\ntwo", cx);
    set_cursor(&view, cx, 5);
    cx.simulate_keystrokes("enter");
    assert_eq!(text(&view, cx), "  one\n  \ntwo");
    cx.simulate_keystrokes("tab");
    assert_eq!(text(&view, cx), "  one\n    \ntwo");
    cx.simulate_keystrokes("backspace");
    assert_eq!(text(&view, cx), "  one\n\ntwo");
    // Tab with a selection indents its lines; Shift-Tab takes the indent back
    cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            v.set_selections(Selection::new(1, 9).into(), cx);
        });
    });
    cx.simulate_keystrokes("tab");
    assert_eq!(text(&view, cx), "      one\n\n    two");
    cx.simulate_keystrokes("shift-tab shift-tab");
    assert_eq!(text(&view, cx), "one\n\ntwo");
}

#[gpui::test]
fn the_clipboard_takes_lines_and_gives_each_cursor_its_own(cx: &mut TestAppContext) {
    let (view, cx) = editor("one\ntwo\nthree", cx);
    set_cursor(&view, cx, 5);
    // nothing selected: the whole line
    cx.dispatch_action(Copy);
    let clipboard = |cx: &mut VisualTestContext| cx.read_from_clipboard().and_then(|i| i.text());
    assert_eq!(clipboard(cx).as_deref(), Some("two\n"));
    cx.dispatch_action(Cut);
    assert_eq!(text(&view, cx), "one\nthree");
    cx.dispatch_action(Paste);
    assert_eq!(text(&view, cx), "one\ntwo\nthree");

    // whole lines go in above the cursor's line, wherever the cursor is in it
    set_cursor(&view, cx, 5);
    cx.dispatch_action(Copy);
    set_cursor(&view, cx, 10);
    cx.dispatch_action(Paste);
    assert_eq!(text(&view, cx), "one\ntwo\ntwo\nthree");
    assert_eq!(spans(&view, cx), [(14, 14)]);
    cx.dispatch_action(Undo);
    assert_eq!(text(&view, cx), "one\ntwo\nthree");

    // two lines copied, two cursors: one line each
    cx.write_to_clipboard(ClipboardItem::new_string("A\r\nB".into()));
    cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            let cursors = vec![Selection::cursor(0), Selection::new(4, 7)];
            v.set_selections(SelectionSet::new(cursors, 0), cx);
        });
    });
    cx.dispatch_action(Paste);
    assert_eq!(text(&view, cx), "Aone\nB\nthree");
    assert_eq!(spans(&view, cx), [(1, 1), (6, 6)]);
}

#[gpui::test]
fn a_composition_is_one_undo_step(cx: &mut TestAppContext) {
    let (view, cx) = editor("ab", cx);
    set_cursor(&view, cx, 1);
    cx.update(|window, cx| {
        view.update(cx, |v, cx| {
            v.replace_and_mark_text_in_range(None, "n", Some(1..1), window, cx);
            v.replace_and_mark_text_in_range(None, "ni", Some(2..2), window, cx);
            assert_eq!(v.marked_text_range(window, cx), Some(1..3));
            assert_eq!(
                v.selected_text_range(false, window, cx).map(|s| s.range),
                Some(3..3)
            );
            v.replace_text_in_range(None, "你", window, cx);
            assert_eq!(v.marked_text_range(window, cx), None);
        });
    });
    assert_eq!(text(&view, cx), "a你b");
    assert_eq!(spans(&view, cx), [(4, 4)]);
    cx.dispatch_action(Undo);
    assert_eq!(text(&view, cx), "ab");
    // the platform counts in UTF-16
    cx.update(|window, cx| {
        view.update(cx, |v, cx| {
            v.replace_text_in_range(Some(1..1), "😀", window, cx);
            let mut adjusted = None;
            assert_eq!(
                v.text_for_range(1..3, &mut adjusted, window, cx).as_deref(),
                Some("😀")
            );
        });
    });
    assert_eq!(text(&view, cx), "a😀b");
}

#[gpui::test]
fn ghost_text_pushes_the_line_along_and_takes_rows_of_its_own(cx: &mut TestAppContext) {
    let (view, cx) = editor("one two\nnext", cx);
    let (cursor, next) = (at(&view, cx, 4), at(&view, cx, 8));
    let (cell, line_height) = cx.read(|cx| {
        let frame = view.read(cx).frame.clone().unwrap();
        (frame.look.cell, frame.look.line_height)
    });
    let set = |cx: &mut VisualTestContext, ghost: Option<GhostText>| {
        cx.update(|_, cx| view.update(cx, |v, cx| v.set_ghost_text(ghost, cx)));
        cx.run_until_parked();
    };
    set(
        cx,
        Some(GhostText {
            offset: 4,
            text: "big \nsmall ".into(),
        }),
    );
    assert_eq!(text(&view, cx), "one two\nnext");
    // the cursor stays where it was, in front of the suggestion
    assert_eq!(at(&view, cx, 4), cursor);
    // "two" follows the suggestion's second row, and the next line moves down a row
    let w = at(&view, cx, 5);
    assert_eq!(w.y - cursor.y, line_height);
    assert!((w.x - cursor.x - cell * 3.).abs() < px(0.01));
    assert_eq!(at(&view, cx, 8).y - next.y, line_height);
    // a click on the suggestion lands at the cursor's place, not inside it
    cx.simulate_click(cursor + point(cell * 3., px(0.)), Modifiers::none());
    assert_eq!(spans(&view, cx), [(4, 4)]);
    set(cx, None);
    assert_eq!(at(&view, cx, 8), next);
}

#[gpui::test]
fn scrolling_follows_the_wheel_and_the_cursor_and_stops_at_the_ends(cx: &mut TestAppContext) {
    let lines = (0..500).fold(String::new(), |all, i| all + &format!("line {i}\n"));
    let (view, cx) = editor(&lines, cx);
    assert_eq!(first_line(&view, cx), 0);
    let wheel = |cx: &mut VisualTestContext, dy: f32| {
        cx.simulate_event(ScrollEvent {
            position: point(px(300.), px(200.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
            ..Default::default()
        });
        cx.run_until_parked();
    };
    let line_height = cx.read(|cx| view.read(cx).frame.as_ref().unwrap().look.line_height);
    wheel(cx, -f32::from(line_height) * 10.5);
    assert_eq!(first_line(&view, cx), 10);
    wheel(cx, 1e6);
    assert_eq!(first_line(&view, cx), 0);
    assert_eq!(cx.read(|cx| view.read(cx).anchor.offset), -frame::TOP_PAD);
    wheel(cx, -1e7);
    // the last line can be scrolled up into the view, never out of it
    let (first, last) = cx.read(|cx| {
        let frame = view.read(cx).frame.clone().unwrap();
        (frame.lines[0].line, frame.lines.last().unwrap().line)
    });
    assert_eq!(last, 500);
    assert!(first > 480 && first < 500, "{first}");

    // moving the cursor brings it back on screen, with a margin
    set_cursor(&view, cx, 0);
    assert_eq!(first_line(&view, cx), 0);
    cx.update(|_, cx| view.update(cx, |v, cx| v.go_to_line(250, cx)));
    cx.run_until_parked();
    let shown = cx.read(|cx| {
        let frame = view.read(cx).frame.clone().unwrap();
        frame.lines[0].line..=frame.lines.last().unwrap().line
    });
    assert!(shown.contains(&248) && shown.contains(&252), "{shown:?}");
    cx.simulate_keystrokes("pagedown");
    let moved = spans(&view, cx)[0].1;
    assert!(moved > lines.find("line 260").unwrap(), "{moved}");
}

#[gpui::test]
fn the_shaped_line_cache_stays_under_its_cap(cx: &mut TestAppContext) {
    let lines = (0..6000).fold(String::new(), |all, i| all + &format!("\\item line {i}\n"));
    let (view, cx) = editor(&lines, cx);
    for _ in 0..400 {
        cx.simulate_event(ScrollEvent {
            position: point(px(300.), px(200.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-390.))),
            ..Default::default()
        });
        cx.run_until_parked();
    }
    assert!(first_line(&view, cx) > 5000);
    let cached = cx.read(|cx| view.read(cx).cache.len());
    assert!(cached > 100 && cached <= SHAPED_LINE_CAP, "{cached}");
}

#[gpui::test]
fn two_views_share_a_document_and_decorations_follow_edits(cx: &mut TestAppContext) {
    let (first, cx) = editor("one two three", cx);
    let document = cx.read(|cx| first.read(cx).document.clone());
    let second = cx.update(|window, cx| cx.new(|cx| EditorView::new(document, window, cx)));
    cx.update(|_, cx| {
        second.update(cx, |v, cx| {
            v.set_selections(SelectionSet::cursor(8), cx);
            v.set_squiggles(
                vec![Squiggle {
                    range: 8..13,
                    kind: SquiggleKind::Spelling,
                }],
                cx,
            );
            let found = 4..7;
            v.set_search_matches(vec![found], Some(0), cx);
            v.set_line_markers(
                vec![LineMarker {
                    line: 0,
                    kind: MarkerKind::Warning,
                }],
                cx,
            );
        });
    });
    set_cursor(&first, cx, 0);
    cx.simulate_keystrokes("enter");
    assert_eq!(text(&second, cx), "\none two three");
    cx.read(|cx| {
        let second = second.read(cx);
        assert_eq!(second.selections.primary().head, 9);
        assert_eq!(second.decorations.squiggles[0].range, 9..14);
        assert_eq!(second.decorations.search_matches.first(), Some(&(5..8)));
        assert_eq!(second.decorations.markers[0].line, 1);
    });
    cx.dispatch_action(DeleteWordLeft);
    assert_eq!(text(&first, cx), "one two three");
    assert_eq!(cx.read(|cx| second.read(cx).selections.primary().head), 8);
}
