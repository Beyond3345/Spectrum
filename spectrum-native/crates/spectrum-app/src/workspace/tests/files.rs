//! What the 3.1 audit found in how the workspace follows its files and its settings: scans, renames, the
//! spelling's dialect, Logs and Fix with AI.

use super::{WorkspaceView, open};
use crate::review::ReviewEvent;
use futures::StreamExt as _;
use gpui_kit::TestAppContext;
use spectrum_lsp::{LanguageServer, ServerConfig, ServerKind};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

/// workspace-17
#[gpui_kit::test]
fn many_changes_at_once_are_a_few_scans(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", "x\n")], cx);
    t.pause();
    let before = t.update(|w, _, _| w.scans);
    t.update(|w, window, cx| {
        for _ in 0..50 {
            w.refresh(window, cx);
        }
    });
    std::fs::write(t.root.join("late.tex"), "x\n").unwrap();
    t.update(WorkspaceView::refresh);
    t.wait("the last change", |w, _| {
        w.items.iter().any(|i| i.rel == Path::new("late.tex"))
    });
    t.pause();
    let scans = t.update(|w, _, _| w.scans) - before;
    // the folder's own watcher may tell of late.tex as well
    assert!(scans <= 4, "{scans} scans");
}

/// workspace-21
#[gpui_kit::test]
fn another_english_changes_the_spelling_check(cx: &mut TestAppContext) {
    let mut t = open(&[("a.txt", "The color of the sky.\n")], cx);
    let marked = |w: &super::WorkspaceView| !w.docs[0].marks.spelling.is_empty();
    t.wait("the Australian check", |w, _| marked(w));
    t.update(|w, window, cx| {
        let mut settings = w.settings.clone();
        settings.languages = vec!["en-US".into()];
        w.use_settings(settings, window, cx);
    });
    t.wait("the American check", |w, _| !marked(w));
}
