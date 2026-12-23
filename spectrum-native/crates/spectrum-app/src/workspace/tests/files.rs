//! What the 3.1 audit found in how the workspace follows its files and its settings: scans, renames, the
//! spelling's dialect, Logs and Fix with AI.

use super::{WorkspaceView, open};
use crate::review::ReviewEvent;
use futures::StreamExt as _;
use gpui_kit::TestAppContext;
#[cfg(unix)]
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

/// workspace-23
#[gpui_kit::test]
fn a_long_list_in_logs_lays_out_only_what_shows(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", "x\n")], cx);
    t.update(|w, window, cx| {
        let diagnostics = (1..=3000).map(|line| spectrum_compile::Diagnostic {
            path: Some("main.tex".into()),
            line: Some(line),
            column: None,
            severity: spectrum_compile::Severity::Warning,
            message: "Overfull".into(),
            kind: spectrum_compile::DiagnosticKind::BadBox,
            context: None,
        });
        w.set_diagnostics(diagnostics.collect());
        w.set_tools_tab(spectrum_theme::ToolsTab::Logs, window, cx);
        w.set_tools_open(true, cx);
    });
    t.cx.run_until_parked();
    assert!(t.cx.debug_bounds("log-row-0").is_some(), "the first shows");
    assert!(
        t.cx.debug_bounds("log-row-2999").is_none(),
        "one far below isn't laid out"
    );
}

#[cfg(unix)]
/// A language server that marks the first three letters of each text it is given or told of.
const SERVER: &str = r#"
import json, sys
def send(m):
    b = json.dumps(m).encode()
    sys.stdout.buffer.write(b"Content-Length: %d\r\n\r\n" % len(b) + b)
    sys.stdout.buffer.flush()
while True:
    n = 0
    while True:
        line = sys.stdin.buffer.readline()
        if not line: sys.exit(0)
        if not line.strip(): break
        if line.lower().startswith(b"content-length:"): n = int(line.split(b":")[1])
    m = json.loads(sys.stdin.buffer.read(n))
    way = m.get("method", "")
    if way == "initialize": send({"jsonrpc": "2.0", "id": m["id"], "result": {"capabilities": {}}})
    elif way in ("textDocument/didOpen", "textDocument/didChange"):
        at = {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 3}}
        send({"jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": {
            "uri": m["params"]["textDocument"]["uri"],
            "diagnostics": [{"range": at, "message": way.split("/")[1]}]}})
    elif "id" in m: send({"jsonrpc": "2.0", "id": m["id"], "result": None})
"#;

#[cfg(unix)]
fn server_said(w: &super::WorkspaceView, what: &str) -> bool {
    w.docs[0].marks.lsp.iter().any(
        |m| matches!(&m.note, crate::workspace::marks::Note::Message(message) if message == what),
    )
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

/// compile-16: what a server said goes with it, and it can be started again.
#[cfg(unix)]
#[gpui_kit::test]
fn a_language_server_that_stops_for_good_takes_its_marks_along(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", "Some text.\n")], cx);
    let script = t.base.join("server.py");
    std::fs::write(&script, format!("#!/usr/bin/env python3{SERVER}")).unwrap();
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    std::fs::set_permissions(&script, mode).unwrap();
    let config = ServerConfig::texlab(script, t.root.clone());
    let started = crate::runtime::spawn_tokio(LanguageServer::start(config));
    let Ok(Ok((server, mut said))) = futures::executor::block_on(started) else {
        eprintln!("skipped: no python3 on this computer");
        return;
    };
    let (send, events) = tokio::sync::mpsc::unbounded_channel();
    t.update(|w, window, cx| w.server_started(ServerKind::TexLab, server, events, window, cx));
    let opened = futures::executor::block_on(said.recv()).unwrap();
    send.send(opened).unwrap();
    t.wait("the server's marks", |w, _| server_said(w, "didOpen"));
    send.send(spectrum_lsp::LspEvent::Failed {
        message: "it stopped 3 times in a row".into(),
    })
    .unwrap();
    t.wait("the marks to go", |w, _| w.docs[0].marks.lsp.is_empty());
}

/// workspace-25
#[gpui_kit::test]
fn fix_with_ai_opens_a_closed_file_first(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", "main\n")], cx);
    std::fs::write(t.root.join("chapter.tex"), "chapter text\n").unwrap();
    t.update(WorkspaceView::refresh);
    t.wait("the chapter in the tree", |w, _| {
        w.items.iter().any(|i| i.rel == Path::new("chapter.tex"))
    });
    let asked: Rc<RefCell<Vec<String>>> = Rc::default();
    let sink = asked.clone();
    t.update(|w, window, cx| {
        w.set_assistant_source(Rc::new(move |_, request| {
            sink.borrow_mut().push(format!("{request:?}"));
            futures::stream::pending().boxed()
        }));
        let fix = ReviewEvent::Fix {
            prompt: "Fix this".into(),
            file: Some("chapter.tex".into()),
            line: Some(1),
        };
        w.set_tools_tab(spectrum_theme::ToolsTab::Review, window, cx);
        let panel = w.review_panel().cloned().unwrap();
        w.on_review_event(&panel, &fix, window, cx);
    });
    for _ in 0..200 {
        t.pause();
        if !asked.borrow().is_empty() {
            break;
        }
    }
    let asked = asked.borrow();
    assert_eq!(asked.len(), 1, "the question was sent");
    assert!(asked[0].contains("chapter text"), "{}", asked[0]);
}

/// workspace-31
#[gpui_kit::test]
fn an_old_file_that_isnt_utf_8_is_edited_in_its_encoding(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", "x\n")], cx);
    // Latin-1 with its inputenc, and Big5
    let latin = b"\\usepackage[latin1]{inputenc}\nCaf\xe9 na\xefve\n";
    let big5 = b"\xa4\xa4\xa4\xe5\xa4\xe5\xa5\xf3\n";
    std::fs::write(t.root.join("latin.tex"), latin).unwrap();
    std::fs::write(t.root.join("big5.tex"), big5).unwrap();
    t.update(WorkspaceView::refresh);
    t.open_file("latin.tex");
    assert!(t.text("latin.tex").contains("Café naïve"));
    t.type_in("latin.tex", "é ");
    t.pause();
    assert_eq!(
        std::fs::read(t.root.join("latin.tex")).unwrap(),
        [b"\xe9 ", &latin[..]].concat()
    );

    t.open_file("big5.tex");
    assert_eq!(t.text("big5.tex"), "中文文件\n");
    t.type_in("big5.tex", "中");
    t.pause();
    assert_eq!(
        std::fs::read(t.root.join("big5.tex")).unwrap(),
        [b"\xa4\xa4", &big5[..]].concat()
    );

    // a character Latin-1 hasn't: nothing is lost, the file is UTF-8 from here on
    t.type_in("latin.tex", "中");
    t.pause();
    let now = std::fs::read(t.root.join("latin.tex")).unwrap();
    let now = String::from_utf8(now).expect("UTF-8");
    assert!(
        now.starts_with("中é ") && now.contains("Café naïve"),
        "{now}"
    );
    t.type_in("latin.tex", "文");
    t.pause();
    assert!(t.disk("latin.tex").starts_with("文中é "));
    assert!(
        t.update(|w, _, _| w.disk_ask.is_empty()),
        "nothing is asked"
    );
}
