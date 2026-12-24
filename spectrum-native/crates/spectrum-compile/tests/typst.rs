//! Typst's export formats and its kept `typst watch`, with the Typst found on this computer (else skipped).
#![allow(clippy::unwrap_used, reason = "test helpers outside #[test] functions")]

#[path = "support/setup.rs"]
mod setup;

use std::io::Read;
use std::path::Path;
use std::time::{Duration, Instant};

use setup::Setup;
use spectrum_compile::{CancelToken, CompileStatus, TypstExport, export_typst, stop_typst_watch};

const TWO_PAGES: &str = "#set document(title: \"Export\")\n= One\n\nText.\n#pagebreak()\n= Two\n";

fn zip_names(file: &Path) -> Vec<String> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(file).unwrap()).unwrap();
    (0..zip.len())
        .map(|i| zip.by_index(i).unwrap().name().to_owned())
        .collect()
}

fn first_in_zip(file: &Path) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(file).unwrap()).unwrap();
    let mut bytes = Vec::new();
    zip.by_index(0).unwrap().read_to_end(&mut bytes).unwrap();
    bytes
}

#[tokio::test]
async fn each_export_format_writes_its_file_and_the_project_keeps_none() {
    let setup = Setup::new(&[("main.typ", TWO_PAGES), ("one.typ", "= Only\n")]);
    if !setup.has("typst") {
        return;
    }
    let out = setup.dir.path().join("exports");
    let export = |format, doc: &str| {
        let request = setup.request(doc);
        let toolchain = setup.toolchain.clone();
        let out = out.clone();
        async move { export_typst(&toolchain, &request, format, &out, &CancelToken::new()).await }
    };
    for (format, ext, magic) in [
        (TypstExport::Png, "png", &b"\x89PNG"[..]),
        (TypstExport::Svg, "svg", &b"<svg"[..]),
    ] {
        let made = export(format, "main.typ").await;
        let file = made.file.clone().unwrap_or_else(|| panic!("{made:?}"));
        assert_eq!(file, out.join(format!("main-{ext}.zip")));
        assert_eq!(
            zip_names(&file),
            [format!("main-1.{ext}"), format!("main-2.{ext}")]
        );
        let page = first_in_zip(&file);
        assert!(page.windows(magic.len()).any(|w| w == magic), "{ext}");
        // one page is one file, not a zip
        let single = export(format, "one.typ").await.file.unwrap();
        assert_eq!(single, out.join(format!("one.{ext}")));
    }
    let html = export(TypstExport::Html, "main.typ").await;
    let file = html.file.unwrap_or_else(|| panic!("{:?}", html.error));
    assert_eq!(file, out.join("main.html"));
    assert!(
        std::fs::read_to_string(file)
            .unwrap()
            .contains("<h2>One</h2>")
    );
    for (format, mark) in [
        (TypstExport::PdfA, "pdfaid"),
        (TypstExport::PdfUa, "pdfuaid"),
    ] {
        let made = export(format, "main.typ").await;
        let pdf = std::fs::read(made.file.unwrap()).unwrap();
        let text = String::from_utf8_lossy(&pdf);
        assert!(
            text.starts_with("%PDF") && text.contains(mark),
            "{format:?}"
        );
    }
    let mut left: Vec<String> = std::fs::read_dir(setup.project())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(left, ["main.typ", "one.typ"]);
    assert!(!setup.dir.path().join("build/main.typ-export").exists());
}

#[tokio::test]
async fn pdf_ua_without_alt_text_fails_at_each_place() {
    let setup = Setup::new(&[
        (
            "maths.typ",
            "#set document(title: \"Maths\")\nLet $x$ and $y$ be.\n",
        ),
        ("untitled.typ", "= One\n"),
    ]);
    if !setup.has("typst") {
        return;
    }
    let out = setup.dir.path().join("exports");
    let toolchain = &setup.toolchain;
    let made = export_typst(
        toolchain,
        &setup.request("maths.typ"),
        TypstExport::PdfUa,
        &out,
        &CancelToken::new(),
    )
    .await;
    assert!(made.file.is_none());
    let places: Vec<_> = made
        .diagnostics
        .iter()
        .map(|d| (d.path.clone().unwrap(), d.line.unwrap(), d.column.unwrap()))
        .collect();
    assert_eq!(
        places,
        [("maths.typ".into(), 2, 4), ("maths.typ".into(), 2, 12)],
        "{}",
        made.log
    );
    assert_eq!(
        made.error.as_deref(),
        Some("maths.typ:2: PDF/UA-1 error: missing alt text (and 1 more, in Logs)")
    );
    assert!(
        made.diagnostics[1]
            .message
            .contains("\nHint: PDF/UA-1 needs alt text on every image and equation")
    );
    let untitled = export_typst(
        toolchain,
        &setup.request("untitled.typ"),
        TypstExport::PdfUa,
        &out,
        &CancelToken::new(),
    )
    .await;
    assert_eq!(
        untitled.error.as_deref(),
        Some("PDF/UA-1 error: missing document title")
    );
}

#[tokio::test]
async fn page_colour_reaches_the_compile_and_the_export() {
    let setup = Setup::new(&[("main.typ", "= Coloured\n")]);
    if !setup.has("typst") {
        return;
    }
    let mut request = setup.request("main.typ");
    request.page_colour = Some("#fdf6e3".into());
    let plain = setup.run(&setup.request("main.typ")).await;
    let plain = std::fs::read(plain.pdf.unwrap()).unwrap();
    let coloured = setup.run(&request).await;
    assert_eq!(
        coloured.status,
        CompileStatus::Succeeded,
        "{}",
        coloured.log
    );
    assert_ne!(std::fs::read(coloured.pdf.unwrap()).unwrap(), plain);
    let out = setup.dir.path().join("exports");
    let png = export_typst(
        &setup.toolchain,
        &request,
        TypstExport::Png,
        &out,
        &CancelToken::new(),
    )
    .await;
    assert!(png.file.is_some(), "{:?}", png.error);
}

/// A long document, so the watcher's incremental compile shows against a fresh one.
fn long_document() -> String {
    "#set heading(numbering: \"1.\")\n#for i in range(200) [\n= Section #i\n#lorem(400)\n\n$ sum_(k=1)^n k = (n(n+1))/2 $\n]\n".to_owned()
}

#[tokio::test]
async fn the_kept_typst_recompiles_changes_faster_than_a_fresh_compile() {
    let setup = Setup::new(&[("main.typ", &long_document())]);
    if !setup.has("typst") {
        return;
    }
    let request = setup.app_request("main.typ");
    let started = Instant::now();
    let first = setup.run(&request).await;
    let first_time = started.elapsed();
    assert_eq!(first.status, CompileStatus::Succeeded, "{}", first.log);
    assert_eq!(first.pdf_copy, Some(setup.project().join("main.pdf")));

    // unchanged but touched: the watcher hears it and its incremental compile answers
    tokio::time::sleep(Duration::from_millis(300)).await;
    setup.write("main.typ", &long_document());
    let started = Instant::now();
    let touched = setup.run(&request).await;
    let touched_time = started.elapsed();
    assert_eq!(touched.status, CompileStatus::Succeeded, "{}", touched.log);

    let started = Instant::now();
    let fresh = setup.run(&setup.request("main.typ")).await;
    let fresh_time = started.elapsed();
    assert_eq!(fresh.status, CompileStatus::Succeeded);
    eprintln!(
        "typst watch: first compile {first_time:?}, touched {touched_time:?}; fresh typst compile {fresh_time:?}"
    );
    assert!(
        touched_time < fresh_time,
        "the kept Typst took {touched_time:?}, a fresh one {fresh_time:?}"
    );

    // a change with an error comes back at its line; fixing it compiles again
    setup.write(
        "main.typ",
        &format!("{}#undefined-thing\n", long_document()),
    );
    let broken = setup.run(&request).await;
    assert_eq!(broken.status, CompileStatus::Failed, "{}", broken.log);
    let error = &broken.diagnostics[0];
    assert_eq!(error.path.as_deref(), Some(Path::new("main.typ")));
    assert_eq!(error.line, Some(8));
    setup.write("main.typ", "= Short now\n");
    let fixed = setup.run(&request).await;
    assert_eq!(fixed.status, CompileStatus::Succeeded, "{}", fixed.log);
    assert_eq!(fixed.diagnostics.len(), 0, "{:?}", fixed.diagnostics);

    // stopped (a project closing), the next compile starts another
    stop_typst_watch(Some(&setup.project()));
    setup.write("main.typ", "= After the stop\n");
    let again = setup.run(&request).await;
    assert_eq!(again.status, CompileStatus::Succeeded, "{}", again.log);
    stop_typst_watch(Some(&setup.project()));
}

#[tokio::test]
async fn markdown_typst_goes_through_the_kept_typst_too() {
    let setup = Setup::new(&[("notes.md", "# Notes\n\nSome text.\n")]);
    if !setup.has("typst") || !setup.has("pandoc") {
        return;
    }
    let mut request = setup.app_request("notes.md");
    request.markdown_engine = spectrum_compile::MarkdownEngine::Typst;
    let made = setup.run(&request).await;
    if let Some(error) = made.error.as_deref().filter(|e| e.contains("or later")) {
        eprintln!("skipped: {error}");
        return;
    }
    assert_eq!(made.status, CompileStatus::Succeeded, "{}", made.log);
    assert!(
        setup
            .project()
            .join(".spectrum/compile/notes.md.typ")
            .is_file()
    );
    stop_typst_watch(Some(&setup.project()));
}

/// Starts a kept Typst and ends without stopping it; run by the test below in a program of its own.
#[tokio::test]
#[ignore = "run by a_program_that_ends_leaves_no_typst_running"]
async fn starts_a_kept_typst_and_ends() {
    let setup = Setup::new(&[("main.typ", "= Kept\n")]);
    let made = setup.run(&setup.app_request("main.typ")).await;
    assert_eq!(made.status, CompileStatus::Succeeded, "{}", made.log);
    // the folder's own name: the path may or may not start with /private
    let root = setup
        .dir
        .path()
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    #[cfg(unix)]
    assert!(running(&root), "no kept Typst for {root}");
    println!("kept Typst under {root}");
}

#[cfg(unix)]
fn running(under: &str) -> bool {
    let found = std::process::Command::new("pgrep")
        .args(["-f", &format!("typst watch --root .*/{under}/")])
        .output()
        .unwrap();
    !found.stdout.is_empty()
}

#[cfg(unix)]
#[test]
fn a_program_that_ends_leaves_no_typst_running() {
    if !Setup::new(&[]).has("typst") {
        return;
    }
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "starts_a_kept_typst_and_ends",
            "--nocapture",
        ])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{text}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let root = text
        .lines()
        .find_map(|l| l.strip_prefix("kept Typst under "))
        .unwrap_or_else(|| panic!("{text}"));
    let started = Instant::now();
    while running(root) {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "Typst still running under {root}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}
