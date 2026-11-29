use super::*;
use serde_json::json;

#[test]
fn completion_items_keep_the_servers_range_order_and_snippets() {
    let buffer = Buffer::from_text("a 😀 \\sec");
    let cursor = buffer.len();
    // as TexLab sends them: the name after the backslash replaced
    let response: CompletionResponse = serde_json::from_value(json!({
        "isIncomplete": true,
        "items": [
            { "label": "subsection", "sortText": "1", "kind": 3,
              "textEdit": { "range": { "start": { "line": 0, "character": 6 }, "end": { "line": 0, "character": 9 } },
                            "newText": "subsection" } },
            { "label": "section", "sortText": "0", "kind": 3, "detail": "built-in",
              "insertTextFormat": 2,
              "textEdit": { "range": { "start": { "line": 0, "character": 6 }, "end": { "line": 0, "character": 9 } },
                            "newText": "section{$1}$0" },
              "documentation": { "kind": "markdown", "value": "Starts a **section**." } }
        ]
    })).unwrap();
    let items = completion_items(&buffer, response, cursor);
    assert_eq!(items[0].label, "section");
    assert_eq!(&buffer.text()[items[0].from..cursor], "sec");
    assert_eq!(
        items[0].insert,
        CompletionInsert::Snippet("section{${1}}${0}".into())
    );
    assert_eq!(items[0].detail.as_deref(), Some("built-in"));
    assert_eq!(items[0].documentation.as_deref(), Some("Starts a section."));
    assert_eq!(items[0].kind, CompletionKind::Function);
    assert!(items.iter().all(|i| i.server));
    // without a range: the word before the cursor
    let plain: CompletionResponse = serde_json::from_value(json!([{ "label": "secret" }])).unwrap();
    let items = completion_items(&buffer, plain, cursor);
    assert_eq!(&buffer.text()[items[0].from..cursor], "sec");
}

#[test]
fn lsp_snippets_become_the_editors() {
    assert_eq!(
        lsp_snippet("#figure(${1:image()}, caption: [$2])$0"),
        "#figure(${1:image()}, caption: [${2}])${0}"
    );
    assert_eq!(lsp_snippet("${1|left,right|} \\$5"), "${1:left} $5");
    assert_eq!(lsp_snippet("${1:a ${2:b} c}"), "${1:a b c}");
    assert_eq!(lsp_snippet("x${TM_SELECTED_TEXT}y"), "xy");
}

#[test]
fn hovers_are_text_and_code() {
    let hover: Hover = serde_json::from_value(json!({
        "contents": { "kind": "markdown",
            "value": "## heading\n```typc\nlet f(x) = x\n```\nSee [the docs](https://typst.app) for **more**." }
    })).unwrap();
    let sections = hover_sections(&hover);
    assert_eq!(sections.len(), 3);
    assert_eq!(
        (sections[0].kind, sections[0].text.as_str()),
        (HoverKind::Text, "heading")
    );
    assert_eq!(
        (sections[1].kind, sections[1].text.as_str()),
        (HoverKind::Code, "let f(x) = x")
    );
    assert_eq!(sections[2].text, "See the docs for more.");
    // TexLab's plain text
    let plain: Hover =
        serde_json::from_value(json!({ "contents": "Knuth, D. (1984). Literate programming." }))
            .unwrap();
    assert_eq!(
        hover_sections(&plain)[0].text,
        "Knuth, D. (1984). Literate programming."
    );
    // TexLab's plain text keeps its asterisks
    let plain: Hover = serde_json::from_value(
        json!({ "contents": { "kind": "plaintext", "value": "Section (A **b**)" } }),
    )
    .unwrap();
    assert_eq!(hover_sections(&plain)[0].text, "Section (A **b**)");
}

#[test]
fn a_renames_edits_reach_every_file() {
    let edit: WorkspaceEdit = serde_json::from_value(json!({
        "changes": { "file:///p/main.tex": [
            { "range": { "start": { "line": 0, "character": 5 }, "end": { "line": 0, "character": 8 } }, "newText": "new" }
        ] },
        "documentChanges": [
            { "textDocument": { "uri": "file:///p/refs.bib", "version": null },
              "edits": [ { "range": { "start": { "line": 0, "character": 9 }, "end": { "line": 0, "character": 12 } }, "newText": "new" } ] }
        ]
    })).unwrap();
    let changes = workspace_changes(edit);
    assert_eq!(changes.len(), 2);
    let edits = &changes
        .iter()
        .find(|(u, _)| u.as_str().ends_with("main.tex"))
        .unwrap()
        .1;
    assert_eq!(
        apply_text_edits("\\ref{old} and 😀\n", edits),
        "\\ref{new} and 😀\n"
    );
}

#[test]
fn definition_takes_the_first_place() {
    let response: GotoDefinitionResponse = serde_json::from_value(json!([{
        "uri": "file:///p/intro.tex",
        "range": { "start": { "line": 3, "character": 0 }, "end": { "line": 3, "character": 4 } }
    }]))
    .unwrap();
    let (uri, range) = definition_target(response).unwrap();
    assert!(uri.as_str().ends_with("intro.tex"));
    assert_eq!(range.start.line, 3);
}

#[test]
fn texlab_symbols_make_a_numbered_outline() {
    let buffer = Buffer::from_text(
        "\\section{Intro}\ntext\n\\begin{figure}\\caption{A}\\end{figure}\n\\subsection{Deep}\n",
    );
    let range = |l1, c1, l2, c2| json!({ "start": { "line": l1, "character": c1 }, "end": { "line": l2, "character": c2 } });
    let symbols: DocumentSymbolResponse = serde_json::from_value(json!([{
        "name": "1 Intro", "kind": 2, "range": range(0, 0, 4, 0), "selectionRange": range(0, 0, 0, 15),
        "children": [
            { "name": "Figure 1: A", "kind": 6, "range": range(2, 0, 2, 38), "selectionRange": range(2, 0, 2, 38) },
            { "name": "1.1 Deep", "kind": 2, "range": range(3, 0, 4, 0), "selectionRange": range(3, 0, 3, 17) }
        ]
    }])).unwrap();
    let outline = symbol_outline(&buffer, symbols);
    let summary: Vec<(OutlineKind, u8, &str, usize)> = outline
        .iter()
        .map(|i| (i.kind, i.level, i.title.as_str(), i.line))
        .collect();
    assert_eq!(
        summary,
        [
            (OutlineKind::Heading, 2, "1 Intro", 0),
            (OutlineKind::Float, 3, "Figure 1: A", 2),
            (OutlineKind::Heading, 3, "1.1 Deep", 3),
        ]
    );
}

/// `spectrum-lsp-fake`, built beside this test when the workspace's tests are built together.
fn fake_server() -> Option<std::path::PathBuf> {
    let exe = if cfg!(windows) {
        "spectrum-lsp-fake.exe"
    } else {
        "spectrum-lsp-fake"
    };
    let deps = std::env::current_exe().ok()?.parent()?.to_path_buf();
    [deps.join(exe), deps.parent()?.join(exe)]
        .into_iter()
        .find(|p| p.is_file())
}

#[tokio::test]
async fn the_fake_servers_answers_reach_the_editor() {
    let Some(program) = fake_server() else {
        eprintln!("skipped: spectrum-lsp-fake isn't built (cargo test --workspace builds it)");
        return;
    };
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("main.typ");
    let text = "abc and #te";
    std::fs::write(&file, text).unwrap();
    let config = spectrum_lsp::ServerConfig::tinymist(program, root.path().to_owned());
    let (server, _events) = spectrum_lsp::LanguageServer::start(config).await.unwrap();
    let uri = spectrum_lsp::file_uri(&file).unwrap();
    server.did_open(uri.clone(), "typst", 1, text.into());
    let buffer = Buffer::from_text(text);
    let cursor = text.len();

    let completion = server
        .completion(&uri, position(&buffer, cursor))
        .await
        .unwrap()
        .unwrap();
    let items = completion_items(&buffer, completion, cursor);
    assert_eq!(items[0].label, "fakeCommand");
    assert_eq!((items[0].from, items[0].past), (0, 0));

    let hover = server
        .hover(&uri, position(&buffer, 1))
        .await
        .unwrap()
        .unwrap();
    let sections = hover_sections(&hover);
    assert_eq!(sections[0].text, "Fake hover");
    assert_eq!(sections[1].kind, HoverKind::Code);

    let definition = server
        .definition(&uri, position(&buffer, 9))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(definition_target(definition).unwrap().0, uri);

    let rename = server
        .rename(&uri, position(&buffer, 1), "xyz")
        .await
        .unwrap()
        .unwrap();
    let changes = workspace_changes(rename);
    assert_eq!(apply_text_edits(text, &changes[0].1), "xyz and #te");
    server.shutdown().await;
}
