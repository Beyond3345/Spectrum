//! Markdown through pandoc and LaTeX or Typst, with the engines on this computer (else skipped): errors and
//! warnings come back at their .md lines, CJK text gets a Unicode engine, a Mermaid block stays code.
#![allow(clippy::unwrap_used, reason = "test helpers outside #[test] functions")]

#[path = "support/setup.rs"]
mod setup;

use std::path::Path;

use setup::Setup;
use spectrum_compile::{
    CompileStatus, Diagnostic, DiagnosticKind, LatexEngine, MarkdownEngine, Severity,
    stop_typst_watch,
};

const REFS: &str = "@book{knuth, author = {Knuth, Donald}, title = {The TeXbook}, year = {1984}}\n";

fn at(d: &Diagnostic) -> (Option<&Path>, Option<u32>) {
    (d.path.as_deref(), d.line)
}

#[tokio::test]
async fn a_latex_error_and_a_missing_citation_come_back_at_their_md_lines() {
    let setup = Setup::new(&[
        (
            "notes.md",
            "---\ntitle: Notes\ninclude:\n  - missing.md\n---\n\n# Heading\n\nSome text here for the first paragraph [@knuth].\n\nThe value is \\badcommand{x} in this\nsentence of the document.\n\nAnd a citation of [@nobody] here.\n",
        ),
        ("refs.bib", REFS),
    ]);
    if !setup.has("pandoc") || !setup.has("pdflatex") {
        return;
    }
    let mut request = setup.request("notes.md");
    request.engine = LatexEngine::PdfLatex;
    let made = setup.run(&request).await;
    let error = made
        .diagnostics
        .iter()
        .find(|d| d.severity == Severity::Error)
        .unwrap_or_else(|| panic!("{:?}\n{}", made.diagnostics, made.log));
    assert_eq!(
        at(error),
        (Some(Path::new("notes.md")), Some(11)),
        "{error:?}"
    );
    assert!(error.message.contains("Undefined control sequence"));
    let citation = made
        .diagnostics
        .iter()
        .find(|d| d.kind == DiagnosticKind::UndefinedCitation)
        .unwrap();
    assert_eq!(
        citation.message,
        "No entry in the bibliography for the citation @nobody."
    );
    assert_eq!(at(citation), (Some(Path::new("notes.md")), Some(14)));
    let missing = made.diagnostics.last().unwrap();
    assert_eq!(missing.kind, DiagnosticKind::MissingFile);
    assert_eq!(at(missing), (Some(Path::new("notes.md")), Some(4)));
}

#[tokio::test]
async fn cjk_text_takes_xelatex_and_a_font_without_its_letters_is_named() {
    let setup = Setup::new(&[(
        "notes.md",
        "# 用水\n\n本報告比較三棟建築的用水量。\n\n한국어\n",
    )]);
    if !setup.has("pandoc") || !setup.has("pdflatex") || !setup.has("xelatex") {
        return;
    }
    let mut request = setup.request("notes.md");
    request.engine = LatexEngine::PdfLatex;
    let made = setup.run(&request).await;
    assert_eq!(made.engine, "xelatex", "{}", made.log);
    assert!(made.log.contains("This compile used XeLaTeX"));
    // no bundled font here: pandoc's Latin Modern has neither the Chinese nor the Korean
    let glyphs: Vec<&Diagnostic> = made
        .diagnostics
        .iter()
        .filter(|d| d.message.contains("so the PDF leaves"))
        .collect();
    assert!(!glyphs.is_empty(), "{:?}\n{}", made.diagnostics, made.log);
    assert_eq!(glyphs[0].line, Some(1));
    assert!(
        glyphs
            .iter()
            .any(|d| d.message.contains("no Korean letters"))
    );
}

#[tokio::test]
async fn a_mermaid_block_compiles_as_code() {
    let setup = Setup::new(&[(
        "notes.md",
        "# Flow\n\n```mermaid\ngraph TD\n  A --> B\n```\n\nAfter the diagram.\n",
    )]);
    if !setup.has("pandoc") || !setup.has("pdflatex") {
        return;
    }
    let mut request = setup.app_request("notes.md");
    request.engine = LatexEngine::PdfLatex;
    let made = setup.run(&request).await;
    assert_eq!(made.status, CompileStatus::Succeeded, "{}", made.log);
    assert!(setup.project().join("notes.pdf").is_file());
}

#[tokio::test]
async fn markdown_through_typst_gets_its_page_colour_and_placed_warnings() {
    let setup = Setup::new(&[(
        "notes.md",
        "# Notes\n\n本報告比較三棟建築的用水量。\n\nSee [@nobody] for more on this subject here.\n",
    )]);
    if !setup.has("pandoc") || !setup.has("typst") {
        return;
    }
    let mut request = setup.app_request("notes.md");
    request.markdown_engine = MarkdownEngine::Typst;
    request.page_colour = Some("#fdf6e3".into());
    let made = setup.run(&request).await;
    if let Some(error) = made.error.as_deref().filter(|e| e.contains("or later")) {
        eprintln!("skipped: {error}");
        return;
    }
    assert_eq!(made.status, CompileStatus::Succeeded, "{}", made.log);
    let kept =
        std::fs::read_to_string(setup.project().join(".spectrum/compile/notes.md.typ")).unwrap();
    assert!(kept.starts_with("#set page(fill: rgb(\"#fdf6e3\"))\n"));
    let citation = made
        .diagnostics
        .iter()
        .find(|d| d.kind == DiagnosticKind::UndefinedCitation)
        .unwrap_or_else(|| panic!("{:?}", made.diagnostics));
    assert_eq!(at(citation), (Some(Path::new("notes.md")), Some(5)));
    stop_typst_watch(Some(&setup.project()));
}
