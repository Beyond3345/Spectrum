//! Find and replace through the bar and the keys.

use super::*;
use crate::SearchQuery;
use crate::view::actions::Find;
use crate::view::find_bar::{FindNext, FindPrevious};

const TEXT: &str = "A domain, its co-domain\nand the domain of f.";

fn finder(cx: &mut TestAppContext) -> (Entity<EditorView>, &mut VisualTestContext) {
    // the bar's fields are the kit's
    cx.update(|cx| {
        spectrum_theme::init(cx);
        SpectrumTheme::apply(ThemeMode::Light, ColourStyle::Spectrum, cx);
    });
    editor(TEXT, cx)
}

fn matches(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> (usize, Option<usize>) {
    cx.read(|cx| {
        let d = view.read(cx).decorations();
        (d.search_matches.len(), d.active_match)
    })
}

fn search(view: &Entity<EditorView>, cx: &mut VisualTestContext, query: SearchQuery) {
    cx.update(|_, cx| view.update(cx, |v, cx| v.set_search_query(query, cx)));
    cx.run_until_parked();
}

#[gpui::test]
fn the_selection_becomes_the_query_and_the_keys_walk_the_matches(cx: &mut TestAppContext) {
    let (view, cx) = finder(cx);
    cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            v.set_selections(Selection::new(2, 8).into(), cx);
        });
    });
    cx.dispatch_action(Find);
    cx.run_until_parked();
    assert!(cx.read(|cx| view.read(cx).is_finding()));
    // co-domain's "domain" too: not whole word yet
    assert_eq!(matches(&view, cx), (3, Some(0)));
    cx.dispatch_action(FindNext);
    assert_eq!(spans(&view, cx), [(17, 23)]);
    cx.dispatch_action(FindNext);
    cx.dispatch_action(FindNext);
    assert_eq!(spans(&view, cx), [(2, 8)], "round the end");
    cx.dispatch_action(FindPrevious);
    assert_eq!(spans(&view, cx), [(32, 38)]);
    assert_eq!(matches(&view, cx), (3, Some(2)));
    // the field is focused with its text selected: typing searches for something else
    cx.simulate_input("its");
    cx.run_until_parked();
    assert_eq!(matches(&view, cx), (1, None));
    // Escape closes the bar and takes the matches away
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!cx.read(|cx| view.read(cx).is_finding()));
    assert_eq!(matches(&view, cx).0, 0);
    cx.simulate_input("x");
    assert!(
        text(&view, cx).contains('x'),
        "the text has the focus again"
    );
}

#[gpui::test]
fn whole_words_patterns_and_replacing(cx: &mut TestAppContext) {
    let (view, cx) = finder(cx);
    cx.dispatch_action(Find);
    search(
        &view,
        cx,
        SearchQuery {
            text: "domain".into(),
            whole_word: true,
            ..SearchQuery::default()
        },
    );
    assert_eq!(matches(&view, cx).0, 3, "co-domain's is a word after the -");
    search(
        &view,
        cx,
        SearchQuery {
            text: r"(\w+)-domain".into(),
            regex: true,
            ..SearchQuery::default()
        },
    );
    assert_eq!(matches(&view, cx).0, 1);
    // Replace selects the match first, then replaces it
    cx.update(|_, cx| view.update(cx, |v, cx| v.replace_next("$1-range", cx)));
    assert_eq!(spans(&view, cx), [(14, 23)]);
    cx.update(|_, cx| view.update(cx, |v, cx| v.replace_next("$1-range", cx)));
    assert_eq!(
        text(&view, cx),
        "A domain, its co-range\nand the domain of f."
    );
    // All is one undo step
    search(
        &view,
        cx,
        SearchQuery {
            text: "DOMAIN".into(),
            ..SearchQuery::default()
        },
    );
    let count = cx.update(|_, cx| view.update(cx, |v, cx| v.replace_all("field", cx)));
    assert_eq!(count, 2);
    assert_eq!(
        text(&view, cx),
        "A field, its co-range\nand the field of f."
    );
    // (the bar has the focus, so the editor is asked directly)
    cx.update(|_, cx| view.update(cx, super::super::EditorView::undo));
    assert_eq!(
        text(&view, cx),
        "A domain, its co-range\nand the domain of f."
    );
    // the matches follow the text
    cx.run_until_parked();
    assert_eq!(matches(&view, cx).0, 2);
    // a pattern that doesn't parse finds nothing
    search(
        &view,
        cx,
        SearchQuery {
            text: "(".into(),
            regex: true,
            ..SearchQuery::default()
        },
    );
    assert_eq!(matches(&view, cx).0, 0);
}

#[gpui::test]
fn go_to_line_asks_then_lands_on_the_line_and_column(cx: &mut TestAppContext) {
    let (view, cx) = finder(cx);
    cx.dispatch_action(crate::view::actions::GoToLine);
    cx.run_until_parked();
    cx.simulate_input("2:5");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(spans(&view, cx), [(28, 28)]);
    // the bar has gone and the text has the focus again
    cx.simulate_input("x");
    assert!(text(&view, cx).starts_with("A domain, its co-domain\nand x"));
}

#[gpui::test]
fn clicking_the_replace_field_focuses_it_instead_of_the_editor(cx: &mut TestAppContext) {
    let (view, cx) = finder(cx);
    cx.dispatch_action(Find);
    cx.run_until_parked();
    cx.simulate_input("domain");
    cx.run_until_parked();
    assert_eq!(matches(&view, cx).0, 3);

    // The 460 px find bar sits at top 8 px, right 20 px in the 600 px window (x = 120..580);
    // its second row (Replace input) is centred vertically around y = 64 px.
    cx.simulate_click(point(px(220.), px(64.)), Modifiers::none());
    cx.run_until_parked();
    cx.simulate_input("codomain");
    cx.run_until_parked();

    assert_eq!(
        text(&view, cx),
        TEXT,
        "clicking and typing in Replace must not fall through to the editor"
    );
    // Pressing Enter in Replace selects the first match, then replaces it with what we typed.
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(
        text(&view, cx),
        "A codomain, its co-domain\nand the domain of f."
    );
}

/// editor-12: Tab goes from field to field as before, then to the buttons, which the keys press.
#[gpui::test]
fn the_keys_reach_the_bars_buttons_after_its_fields(cx: &mut TestAppContext) {
    let (view, cx) = finder(cx);
    cx.dispatch_action(Find);
    cx.simulate_input("DOMAIN");
    cx.run_until_parked();
    assert_eq!(matches(&view, cx).0, 3);
    let next = |cx: &mut VisualTestContext| cx.update(|window, cx| window.focus_next(cx));
    next(cx);
    cx.simulate_input("range");
    next(cx);
    // match case, pressed by the space bar as it comes up
    cx.simulate_keystrokes("space");
    let keystroke = gpui::Keystroke::parse("space").unwrap();
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
    cx.run_until_parked();
    assert_eq!(matches(&view, cx).0, 0, "no capitals in the text");
    assert_eq!(text(&view, cx), TEXT, "nothing went into the editor");
}

#[gpui::test]
fn line_starts_are_walked_and_replace_all_says_how_many(cx: &mut TestAppContext) {
    let (view, cx) = finder(cx);
    cx.dispatch_action(Find);
    let starts = SearchQuery {
        text: "^".into(),
        regex: true,
        ..SearchQuery::default()
    };
    search(&view, cx, starts);
    set_cursor(&view, cx, 3);
    let step = |cx: &mut VisualTestContext, forward| {
        cx.update(|_, cx| view.update(cx, |v, cx| v.find_next(forward, cx)));
        spans(&view, cx)
    };
    assert_eq!(step(cx, true), [(24, 24)]);
    assert_eq!(
        step(cx, true),
        [(0, 0)],
        "round the end, not the same place again"
    );
    assert_eq!(step(cx, false), [(24, 24)]);
    cx.update(|_, cx| view.update(cx, |v, cx| v.replace_all("% ", cx)));
    assert_eq!(
        text(&view, cx),
        "% A domain, its co-domain\n% and the domain of f."
    );
    cx.run_until_parked();
    let replaced = |cx: &mut VisualTestContext| {
        cx.read(|cx| view.read(cx).find.bar.clone().unwrap().read(cx).replaced())
    };
    assert_eq!(replaced(cx), Some(2));
    assert_eq!(step(cx, true).len(), 1);
    cx.run_until_parked();
    assert_eq!(replaced(cx), None, "gone with the next step");
}

#[gpui::test]
fn the_matches_after_a_replace_are_where_they_are(cx: &mut TestAppContext) {
    let (view, cx) = finder(cx);
    cx.dispatch_action(Find);
    let domain = SearchQuery {
        text: "domain".into(),
        ..SearchQuery::default()
    };
    search(&view, cx, domain);
    let shown = cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            v.replace_next("set", cx);
            v.replace_next("set", cx);
        });
        // the document's event has come; the search it starts has not finished
        view.read(cx).decorations().search_matches.clone()
    });
    assert_eq!(shown, [14..20, 29..35]);
    let after = cx.read(|cx| view.read(cx).decorations().search_matches.clone());
    assert_eq!(after, [14..20, 29..35]);
}
