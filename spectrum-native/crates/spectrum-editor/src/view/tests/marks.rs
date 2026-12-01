//! The maths preview's requests, Preview this figure, to-do highlights and the environment at
//! the cursor.

use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::view::actions::{Cancel, PreviewFigure};
use crate::{
    Edit, MATHS_PREVIEW_DELAY, PreviewEvent, TodoGone, TodoMark, Transaction, TypingSettings,
};

fn listen(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Rc<RefCell<Vec<PreviewEvent>>> {
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    cx.update(|_, cx| {
        cx.subscribe(view, move |_, event: &PreviewEvent, _| {
            sink.borrow_mut().push(event.clone());
        })
        .detach();
    });
    events
}

fn rest(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(MATHS_PREVIEW_DELAY * 2);
    cx.run_until_parked();
}

#[gpui::test]
fn the_maths_at_the_cursor_is_asked_for_once_it_rests(cx: &mut TestAppContext) {
    let text = "Let $x^2 + 1$ be positive.\n\nThen \\[ y \\] too.";
    let (view, cx) = editor(text, cx);
    let events = listen(&view, cx);
    // off until Settings › Editor turns it on
    set_cursor(&view, cx, 7);
    rest(cx);
    assert!(events.borrow().is_empty(), "off by default");
    cx.update(|_, cx| {
        cx.set_global(TypingSettings {
            maths_preview: true,
            ..TypingSettings::default()
        });
    });
    set_cursor(&view, cx, 0);
    set_cursor(&view, cx, 7);
    assert!(events.borrow().is_empty(), "not before the cursor rests");
    rest(cx);
    let asked = events.borrow().clone();
    assert!(
        matches!(asked.as_slice(), [PreviewEvent::Maths(span)] if span.tex == "x^2 + 1" && !span.display),
        "{asked:?}"
    );
    // moving inside the same maths doesn't ask again
    set_cursor(&view, cx, 9);
    rest(cx);
    assert_eq!(events.borrow().len(), 1);
    cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            v.set_maths_note("x^2 + 1", "No preview: nothing", cx);
        });
    });
    // Escape hides it until the cursor leaves that maths
    cx.dispatch_action(Cancel);
    assert!(matches!(
        events.borrow().last(),
        Some(PreviewEvent::MathsHidden)
    ));
    set_cursor(&view, cx, 10);
    rest(cx);
    assert!(cx.read(|cx| view.read(cx).maths_preview().is_none()));
    set_cursor(&view, cx, text.find(" y ").unwrap() + 1);
    rest(cx);
    assert!(matches!(events.borrow().last(), Some(PreviewEvent::Maths(s)) if s.display));
    // out of maths: gone
    set_cursor(&view, cx, 2);
    rest(cx);
    assert!(matches!(
        events.borrow().last(),
        Some(PreviewEvent::MathsHidden)
    ));
    // the setting turns it off
    cx.update(|_, cx| {
        cx.set_global(TypingSettings {
            maths_preview: false,
            ..TypingSettings::default()
        });
    });
    set_cursor(&view, cx, 7);
    rest(cx);
    assert!(cx.read(|cx| view.read(cx).maths_preview().is_none()));
}

#[gpui::test]
fn preview_this_figure_asks_for_the_picture_at_the_cursor(cx: &mut TestAppContext) {
    let tikz = "\\begin{tikzpicture}\n  \\draw (0,0) -- (1,1);\n\\end{tikzpicture}";
    let (view, cx) = editor(&format!("Text.\n{tikz}\n"), cx);
    let events = listen(&view, cx);
    set_cursor(&view, cx, 30);
    cx.dispatch_action(PreviewFigure);
    assert!(
        matches!(events.borrow().last(), Some(PreviewEvent::Figure(p)) if p.piece == tikz),
        "{:?}",
        events.borrow()
    );
    set_cursor(&view, cx, 2);
    let before = events.borrow().len();
    cx.dispatch_action(PreviewFigure);
    assert_eq!(events.borrow().len(), before, "in text: nothing");
}

#[gpui::test]
fn todo_highlights_follow_typing_and_other_changes(cx: &mut TestAppContext) {
    let text = "Intro.\nThe result holds for all n.\nEnd.";
    let (view, cx) = editor(text, cx);
    let from = text.find("result").unwrap();
    cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            v.set_todo_marks(
                vec![TodoMark {
                    id: "t".into(),
                    range: from..from + 6,
                    hue: 3,
                    title: "Cite this".into(),
                    words: "result".into(),
                    gone: None,
                }],
                cx,
            );
        });
    });
    let mark = |cx: &mut VisualTestContext| cx.read(|cx| view.read(cx).todo_marks()[0].clone());
    let shown = |cx: &mut VisualTestContext| {
        let m = mark(cx);
        m.gone
            .map_or_else(|| text_of(&view, cx, m.range), |g| format!("{g:?}"))
    };
    // typed just before and just after: not taken in; typed inside: widened
    set_cursor(&view, cx, from);
    cx.simulate_input("main ");
    assert_eq!(shown(cx), "result");
    let inside = mark(cx).range.start + 3;
    set_cursor(&view, cx, inside);
    cx.simulate_input("ULT");
    assert_eq!(
        (shown(cx), mark(cx).words),
        ("resULTult".into(), "resULTult".into())
    );
    // its words deleted: gone; Undo brings them and the highlight back
    let range = mark(cx).range;
    cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            v.set_selections(Selection::new(range.start, range.end).into(), cx);
        });
    });
    cx.simulate_keystrokes("backspace");
    cx.run_until_parked();
    assert_eq!(shown(cx), "Removed");
    cx.dispatch_action(Undo);
    cx.run_until_parked();
    assert_eq!(shown(cx), "resULTult");

    // a change that isn't typing (an agent, a pull): found where it moved, or let go
    let document = cx.read(|cx| view.read(cx).document().clone());
    let program = |cx: &mut VisualTestContext, edit: Edit| {
        cx.update(|_, cx| {
            document.update(cx, |d, cx| {
                let none = SelectionSet::cursor(0);
                d.apply(Transaction::new(vec![edit]), &none, None, cx);
            });
        });
        cx.run_until_parked();
    };
    program(cx, Edit::new(0..0, "Pulled line.\n"));
    assert_eq!(shown(cx), "resULTult");
    let start = mark(cx).range.start;
    program(cx, Edit::new(start + 1..start + 2, "X"));
    assert_eq!(mark(cx).gone, Some(TodoGone::Changed));
}

fn text_of(view: &Entity<EditorView>, cx: &mut VisualTestContext, range: Range<usize>) -> String {
    text(view, cx)[range].to_owned()
}

#[gpui::test]
fn todo_forms_and_the_environment_at_the_cursor(cx: &mut TestAppContext) {
    let text = "\\begin{itemize}\n  \\item One % TODO cite\n  \\item \\todo{fix}\n\\end{itemize}";
    let (view, cx) = editor(text, cx);
    rest(cx);
    let forms = cx.read(|cx| view.read(cx).todo_forms().to_vec());
    let words: Vec<&str> = forms.iter().map(|r| &text[r.clone()]).collect();
    assert_eq!(words, ["TODO", "\\todo"]);
    set_cursor(&view, cx, text.find("One").unwrap());
    let env = cx.read(|cx| view.read(cx).environment_at_cursor(cx));
    assert_eq!(env.as_deref(), Some("itemize"));
    set_cursor(&view, cx, text.len());
    assert_eq!(cx.read(|cx| view.read(cx).environment_at_cursor(cx)), None);
}

#[gpui::test]
fn a_flashed_line_holds_then_fades(cx: &mut TestAppContext) {
    use std::time::{Duration, Instant};
    let (view, cx) = editor("one\ntwo\n", cx);
    cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            v.flash_line(1, gpui::red(), Duration::from_secs(2), cx);
        });
    });
    let flash = cx.read(|cx| view.read(cx).decorations().flash).unwrap();
    assert_eq!(flash.line, 1);
    let at = |ms| flash.strength(flash.started + Duration::from_millis(ms));
    assert_eq!(at(1_000), Some(1.));
    assert!(at(2_300).is_some_and(|s| s > 0. && s < 1.));
    assert_eq!(at(3_000), None);
    assert!(flash.strength(Instant::now()).is_some());
}
