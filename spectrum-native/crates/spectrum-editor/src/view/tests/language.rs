//! The completion list, the hover and the quick-fix menu, through the keys.

use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::{CompletionItem, CompletionKind};

fn events(
    view: &Entity<EditorView>,
    cx: &mut VisualTestContext,
) -> Rc<RefCell<Vec<LanguageEvent>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let sink = seen.clone();
    cx.update(|_, cx| {
        cx.subscribe(view, move |_, event: &LanguageEvent, _| {
            sink.borrow_mut().push(event.clone());
        })
        .detach();
    });
    seen
}

fn labels(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<String> {
    cx.read(|cx| view.read(cx).completion_labels())
}

#[gpui::test]
fn typing_a_command_lists_it_and_return_takes_it(cx: &mut TestAppContext) {
    let (view, cx) = editor("\\begin{document}\n\n\\end{document}", cx);
    let seen = events(&view, cx);
    set_cursor(&view, cx, 17);
    cx.simulate_input("$\\alp");
    cx.run_until_parked();
    assert_eq!(
        labels(&view, cx).first().map(String::as_str),
        Some("\\alpha")
    );
    assert!(matches!(
        seen.borrow().last(),
        Some(LanguageEvent::Complete { offset: 22, .. })
    ));
    cx.simulate_keystrokes("enter");
    assert_eq!(
        text(&view, cx),
        "\\begin{document}\n$\\alpha$\n\\end{document}"
    );
    assert!(!cx.read(|cx| view.read(cx).is_completing()));
}

#[gpui::test]
fn arrows_move_tab_fills_in_and_escape_closes(cx: &mut TestAppContext) {
    let (view, cx) = editor("\\begin{document}\n\n\\end{document}", cx);
    set_cursor(&view, cx, 17);
    cx.simulate_input("\\beg");
    cx.run_until_parked();
    // what every \begin{…} shares goes in, and the list stays
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    assert_eq!(
        text(&view, cx),
        "\\begin{document}\n\\begin{\n\\end{document}"
    );
    assert!(cx.read(|cx| view.read(cx).is_completing()));
    cx.simulate_input("itemiz");
    cx.run_until_parked();
    assert_eq!(labels(&view, cx)[0], "\\begin{itemize}");
    cx.simulate_keystrokes("tab");
    assert_eq!(
        text(&view, cx),
        "\\begin{document}\n\\begin{itemize}\n    \\item \n\\end{itemize}\n\\end{document}"
    );
    cx.simulate_input("\\sect");
    cx.run_until_parked();
    assert!(cx.read(|cx| view.read(cx).is_completing()));
    cx.simulate_keystrokes("down escape");
    assert!(!cx.read(|cx| view.read(cx).is_completing()));
    // Escape left the text alone
    assert!(text(&view, cx).contains("\\item \\sect\n"));
}

#[gpui::test]
fn the_servers_items_join_the_list(cx: &mut TestAppContext) {
    let (view, cx) = editor_in("#let x = 1\n#te", Some(Language::Typst), cx);
    set_cursor(&view, cx, 14);
    cx.update(|_, cx| view.update(cx, |v, cx| v.show_completions(false, cx)));
    cx.run_until_parked();
    assert_eq!(labels(&view, cx).first().map(String::as_str), Some("text"));
    let mut server = CompletionItem::new("terms-extra", CompletionKind::Function, 12);
    server.detail = Some("Tinymist".into());
    let duplicate = CompletionItem::new("text", CompletionKind::Function, 12);
    cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            v.add_server_completions(14, vec![server, duplicate], cx);
        });
    });
    let shown = labels(&view, cx);
    assert!(shown.contains(&"terms-extra".to_owned()));
    assert_eq!(shown.iter().filter(|l| *l == "text").count(), 1);
}

/// Z4: the library's items list under the project's keys; taking one puts its key in and says so.
#[gpui::test]
fn a_library_item_lists_last_and_its_pick_is_told(cx: &mut TestAppContext) {
    let (view, cx) = editor("See \\cite{vas}", cx);
    let seen = events(&view, cx);
    set_cursor(&view, cx, 13);
    cx.update(|_, cx| view.update(cx, |v, cx| v.show_completions(false, cx)));
    cx.run_until_parked();
    let mut item = CompletionItem::new("vaswani2017", CompletionKind::Citation, 10);
    item.filter = Some("vaswani2017 Attention Is All You Need Vaswani 2017".into());
    item.library = Some("ABCD1234".into());
    let own = CompletionItem::new("vasquez", CompletionKind::Citation, 10);
    cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            v.add_server_completions(13, vec![own], cx);
            v.add_library_completions(13, vec![item], cx);
        });
    });
    assert_eq!(labels(&view, cx), ["vasquez", "vaswani2017"]);
    cx.simulate_keystrokes("down enter");
    assert_eq!(text(&view, cx), "See \\cite{vaswani2017}");
    assert_eq!(
        seen.borrow().last(),
        Some(&LanguageEvent::LibraryPicked {
            item_key: "ABCD1234".into(),
            key: "vaswani2017".into(),
            at: 10,
        })
    );
}

#[gpui::test]
fn hover_shows_where_the_pointer_rests_and_goes_on_a_key(cx: &mut TestAppContext) {
    let (view, cx) = editor("See \\ref{sec:intro} here", cx);
    let info = HoverInfo {
        range: 4..19,
        sections: vec![HoverSection {
            kind: HoverKind::Text,
            text: "Section 1: Introduction".into(),
        }],
    };
    // not asked for: refused
    cx.update(|_, cx| view.update(cx, |v, cx| v.show_hover(info.clone(), cx)));
    assert!(cx.read(|cx| view.read(cx).hover().is_none()));
    cx.update(|_, cx| view.update(cx, |v, cx| v.hover_moved(Some(8), cx)));
    cx.executor().advance_clock(HOVER_DELAY * 2);
    cx.run_until_parked();
    cx.update(|_, cx| view.update(cx, |v, cx| v.show_hover(info.clone(), cx)));
    assert!(cx.read(|cx| view.read(cx).hover().is_some()));
    cx.simulate_keystrokes("right");
    assert!(cx.read(|cx| view.read(cx).hover().is_none()));
}

#[gpui::test]
fn a_fix_replaces_the_word_or_sends_its_command(cx: &mut TestAppContext) {
    let (view, cx) = editor("The colur is red", cx);
    let seen = events(&view, cx);
    let menu = FixMenu {
        range: 4..9,
        title: "“colur” isn’t in the dictionary".into(),
        items: vec![
            FixItem {
                label: "colour".into(),
                kind: FixKind::Suggestion,
                action: FixAction::Replace("colour".into()),
            },
            FixItem {
                label: "Add to dictionary".into(),
                kind: FixKind::Dictionary,
                action: FixAction::Command("dictionary:personal:colur".into()),
            },
        ],
    };
    cx.update(|_, cx| view.update(cx, |v, cx| v.show_fixes(menu.clone(), cx)));
    cx.simulate_keystrokes("down enter");
    assert_eq!(
        seen.borrow().last(),
        Some(&LanguageEvent::FixCommand(
            "dictionary:personal:colur".into()
        ))
    );
    assert_eq!(text(&view, cx), "The colur is red");
    cx.update(|_, cx| view.update(cx, |v, cx| v.show_fixes(menu, cx)));
    cx.simulate_keystrokes("enter");
    assert_eq!(text(&view, cx), "The colour is red");
    assert!(cx.read(|cx| view.read(cx).fixes().is_none()));
}

#[gpui::test]
fn keys_ask_for_definition_references_rename_and_fixes(cx: &mut TestAppContext) {
    let (view, cx) = editor("\\ref{a}", cx);
    let seen = events(&view, cx);
    set_cursor(&view, cx, 5);
    cx.simulate_keystrokes("f12 shift-f12 f2");
    cx.dispatch_action(super::super::actions::ShowFixes);
    assert_eq!(
        *seen.borrow(),
        [
            LanguageEvent::Definition { offset: 5 },
            LanguageEvent::References { offset: 5 },
            LanguageEvent::Rename { offset: 5 },
            LanguageEvent::Fixes { offset: 5 },
        ]
    );
}
