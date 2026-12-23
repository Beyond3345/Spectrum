//! Suggested edits in block rows (Accept, Reject, undo) and ghost text's Tab and Escape.

use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::view::actions::{Cancel, Paste, Tab, Undo};
use crate::{Edit, GhostEvent, GhostText, HunkBlock, HunkEvent, Transaction};

const TEXT: &str = "one\ntwo\nthree\n";

fn listen<E: Clone + 'static>(
    view: &Entity<EditorView>,
    cx: &mut VisualTestContext,
) -> Rc<RefCell<Vec<E>>>
where
    EditorView: gpui::EventEmitter<E>,
{
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    cx.update(|_, cx| {
        cx.subscribe(view, move |_, event: &E, _| {
            sink.borrow_mut().push(event.clone());
        })
        .detach();
    });
    events
}

/// "two" becomes two lines.
fn offer(view: &Entity<EditorView>, cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            let block = HunkBlock {
                id: 7,
                range: 4..8,
                text: "TWO\nand a half\n".into(),
            };
            v.set_hunk_blocks(vec![block], cx);
        });
    });
    cx.run_until_parked();
}

fn button(
    view: &Entity<EditorView>,
    cx: &mut VisualTestContext,
    accept: bool,
) -> gpui::Point<gpui::Pixels> {
    cx.read(|cx| {
        let frame = view.read(cx).frame.clone().unwrap();
        let buttons = crate::element::hunk_buttons(&frame);
        let (bounds, _) = buttons
            .iter()
            .find(|(_, e)| matches!(e, HunkEvent::Accept(_)) == accept)
            .unwrap();
        bounds.center()
    })
}

#[gpui::test]
fn a_block_takes_rows_under_its_lines_and_changes_nothing_until_accepted(cx: &mut TestAppContext) {
    let (view, cx) = editor(TEXT, cx);
    let events = listen::<HunkEvent>(&view, cx);
    offer(&view, cx);
    // two new lines and the row of buttons hang under line 1
    let rows = cx.read(|cx| view.read(cx).rows.rows(1));
    assert_eq!(rows, 4);
    let third = cx.read(|cx| view.read(cx).frame.clone().unwrap().line(2).unwrap().y);
    let second = cx.read(|cx| view.read(cx).frame.clone().unwrap().line(1).unwrap().y);
    let line_height = cx.read(|cx| view.read(cx).frame.clone().unwrap().look.line_height);
    assert_eq!(third - second, line_height * 4.);

    let at = button(&view, cx, true);
    cx.simulate_click(at, Modifiers::none());
    assert_eq!(events.borrow().as_slice(), [HunkEvent::Accept(7)]);
    assert_eq!(text(&view, cx), TEXT, "Accept asks; the owner applies");

    let applied = cx.update(|_, cx| view.update(cx, |v, cx| v.apply_hunk(7, cx)));
    assert!(applied);
    assert_eq!(text(&view, cx), "one\nTWO\nand a half\nthree\n");
    assert!(cx.read(|cx| view.read(cx).hunk_blocks().is_empty()));

    cx.dispatch_action(Undo);
    assert_eq!(text(&view, cx), TEXT, "one undo step");
}

#[gpui::test]
fn reject_takes_the_block_away_and_blocks_follow_edits(cx: &mut TestAppContext) {
    let (view, cx) = editor(TEXT, cx);
    let events = listen::<HunkEvent>(&view, cx);
    offer(&view, cx);
    // typing above moves the block with its lines
    set_cursor(&view, cx, 0);
    cx.simulate_input("zero\n");
    let range = cx.read(|cx| view.read(cx).hunk_blocks()[0].range.clone());
    assert_eq!(range, 9..13);

    let at = button(&view, cx, false);
    cx.simulate_click(at, Modifiers::none());
    assert_eq!(events.borrow().as_slice(), [HunkEvent::Reject(7)]);
    assert!(cx.read(|cx| view.read(cx).hunk_blocks().is_empty()));
    assert_eq!(text(&view, cx), format!("zero\n{TEXT}"));
    assert_eq!(cx.read(|cx| view.read(cx).rows.rows(2)), 1);
}

#[gpui::test]
fn tab_takes_ghost_text_and_escape_drops_it(cx: &mut TestAppContext) {
    let (view, cx) = editor(TEXT, cx);
    let events = listen::<GhostEvent>(&view, cx);
    let ghost = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            view.update(cx, |v, cx| {
                v.set_ghost_text(
                    Some(GhostText {
                        offset: 3,
                        text: " more".into(),
                    }),
                    cx,
                );
            });
        });
    };
    set_cursor(&view, cx, 3);
    ghost(cx);
    cx.dispatch_action(Tab);
    assert_eq!(text(&view, cx), "one more\ntwo\nthree\n");
    assert_eq!(cx.read(|cx| view.read(cx).selections().primary().head), 8);

    set_cursor(&view, cx, 3);
    ghost(cx);
    cx.dispatch_action(Cancel);
    assert!(cx.read(|cx| view.read(cx).decorations().ghost.is_none()));
    assert_eq!(
        events.borrow().as_slice(),
        [GhostEvent::Accepted, GhostEvent::Dismissed]
    );
    // with nothing to take, Tab indents as before
    cx.dispatch_action(Tab);
    assert_eq!(text(&view, cx), "one  more\ntwo\nthree\n");
}

#[gpui::test]
fn review_keys_step_between_blocks_and_find_the_one_at_the_caret(cx: &mut TestAppContext) {
    let (view, cx) = editor("a\nb\nc\nd\ne\n", cx);
    cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            // "b" replaced (hangs under line 1) and two lines put in before "e" (under line 3)
            let blocks = vec![
                HunkBlock {
                    id: 2,
                    range: 8..8,
                    text: "x\ny\n".into(),
                },
                HunkBlock {
                    id: 1,
                    range: 2..4,
                    text: "B\n".into(),
                },
            ];
            v.set_hunk_blocks(blocks, cx);
            v.go_to_line(0, cx);
        });
    });
    let at = |cx: &mut VisualTestContext| cx.read(|cx| view.read(cx).hunk_at_cursor(cx));
    let line = |cx: &mut VisualTestContext| {
        cx.read(|cx| {
            let v = view.read(cx);
            v.document()
                .read(cx)
                .buffer()
                .offset_to_point(v.selections().primary().head)
                .line
        })
    };
    assert_eq!(at(cx), Some(1), "before any block: the next one");
    let step = |forward, cx: &mut VisualTestContext| {
        cx.update(|_, cx| view.update(cx, |v, cx| v.step_hunk(forward, cx)))
    };
    assert!(!step(false, cx), "nothing before the first");
    assert!(step(true, cx));
    assert_eq!((line(cx), at(cx)), (1, Some(1)));
    assert!(step(true, cx));
    assert_eq!((line(cx), at(cx)), (3, Some(2)));
    assert!(!step(true, cx), "nothing after the last");
    assert!(step(false, cx));
    assert_eq!((line(cx), at(cx)), (1, Some(1)));
}

/// B-013: what the person does in the editor is their own text; an accepted AI block, taken ghost text and an
/// edit the app makes are not, until the next save. A save writes through a link only what is all their own.
#[gpui::test]
fn only_what_the_person_does_here_is_their_own_text(cx: &mut TestAppContext) {
    let (view, cx) = editor(TEXT, cx);
    let own =
        |cx: &mut VisualTestContext| cx.read(|cx| view.read(cx).document().read(cx).all_own());
    let saved = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            view.update(cx, |v, cx| {
                v.document.update(cx, SharedDocument::mark_saved);
            });
        });
    };
    set_cursor(&view, cx, 0);
    cx.simulate_input("typed ");
    cx.write_to_clipboard(ClipboardItem::new_string("pasted ".into()));
    cx.dispatch_action(Paste);
    cx.dispatch_action(Tab);
    cx.dispatch_action(Undo);
    assert_eq!(text(&view, cx), format!("typed pasted {TEXT}"));
    assert!(own(cx), "typing, the clipboard and undo");

    offer(&view, cx);
    cx.update(|_, cx| view.update(cx, |v, cx| v.apply_hunk(7, cx)));
    assert!(!own(cx), "an accepted block");
    cx.simulate_input("more ");
    assert!(!own(cx), "typing after it doesn't make it theirs");
    saved(cx);
    assert!(own(cx));

    let end = cx.read(|cx| view.read(cx).selections().primary().head);
    cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            let ghost = GhostText {
                offset: end,
                text: " ghost".into(),
            };
            v.set_ghost_text(Some(ghost), cx);
        });
    });
    cx.dispatch_action(Tab);
    assert!(text(&view, cx).contains(" ghost"));
    assert!(!own(cx), "ghost text");
    saved(cx);

    cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            v.edit(Transaction::new(vec![Edit::new(0..0, "theirs ")]), cx)
        })
    });
    assert!(!own(cx), "an edit the app makes");
}

#[gpui::test]
fn a_block_is_shaped_again_for_a_new_theme(cx: &mut TestAppContext) {
    cx.update(|cx| {
        spectrum_theme::init(cx);
        SpectrumTheme::apply(ThemeMode::Light, ColourStyle::Spectrum, cx);
    });
    let (view, cx) = editor(TEXT, cx);
    offer(&view, cx);
    let shaped = |cx: &mut VisualTestContext| cx.read(|cx| view.read(cx).blocks.first());
    let light = shaped(cx).unwrap();
    cx.update(|_, cx| SpectrumTheme::apply(ThemeMode::Dark, ColourStyle::Spectrum, cx));
    cx.run_until_parked();
    assert!(!Rc::ptr_eq(&light, &shaped(cx).unwrap()));
}
