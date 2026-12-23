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

/// workspace-22
#[cfg(unix)]
#[gpui_kit::test]
fn the_language_server_follows_a_rename(cx: &mut TestAppContext) {
    let mut t = open(&[("old.txt", "Some text.\n")], cx);
    let script = t.base.join("server.py");
    std::fs::write(&script, format!("#!/usr/bin/env python3{SERVER}")).unwrap();
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    std::fs::set_permissions(&script, mode).unwrap();
    let config = ServerConfig::texlab(script, t.root.clone());
    let started = crate::runtime::spawn_tokio(LanguageServer::start(config));
    let Ok(Ok((server, events))) = futures::executor::block_on(started) else {
        eprintln!("skipped: no python3 on this computer");
        return;
    };
    t.update(|w, window, cx| w.server_started(ServerKind::TexLab, server, events, window, cx));

    // plain text becomes LaTeX: coloured, and the server hears of it
    t.update(|w, window, cx| w.move_path("old.txt".into(), "a.tex".into(), None, window, cx));
    t.wait("the server to have the file", |w, _| {
        server_said(w, "didOpen")
    });
    t.update(|w, _, cx| {
        let language = w.docs[0]
            .document
            .read(cx)
            .syntax()
            .map(spectrum_editor::Syntax::language);
        assert_eq!(language, Some(spectrum_editor::Language::Latex));
    });
    // and under its next name it hears of the typing
    t.update(|w, window, cx| w.move_path("a.tex".into(), "b.tex".into(), None, window, cx));
    t.wait("the move", |w, _| w.docs[0].rel == Path::new("b.tex"));
    t.type_in("b.tex", "More. ");
    t.wait("the server to hear of the typing", |w, _| {
        server_said(w, "didChange")
    });
    // text again: nothing of the server's stays
    t.update(|w, window, cx| w.move_path("b.tex".into(), "c.txt".into(), None, window, cx));
    t.wait("the server's marks to go", |w, _| {
        w.docs[0].rel == Path::new("c.txt") && w.docs[0].marks.lsp.is_empty()
    });
}
