//! The precompiled preamble, Compile with page colour and the Tectonic warm-up, with the engines on this computer.
//! An engine that isn't installed (or a Tectonic that can't reach its server) skips its test with a line saying so.
#![allow(clippy::unwrap_used, reason = "test helpers outside #[test] functions")]

use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use spectrum_compile::{
    CancelToken, CompileOutcome, CompileRequest, CompileStatus, EngineManifest, Engines,
    LatexEngine, Toolchain, WarmUpState, compile, find_executable, warm_up_tectonic,
};
use spectrum_core::AppPaths;

fn search_path() -> OsString {
    let path = std::env::var("PATH").unwrap_or_default();
    if cfg!(windows) {
        return path.into();
    }
    spectrum_compile::unix_search_path(&path, &std::env::var("HOME").unwrap_or_default()).into()
}

struct Setup {
    dir: tempfile::TempDir,
    toolchain: Toolchain,
}

impl Setup {
    /// A data folder and a "bundled" folder holding this computer's `tectonic` and `typst`, with `path` as the
    /// search PATH.
    fn new(path: OsString) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let bundled = dir.path().join("app");
        std::fs::create_dir_all(&bundled).unwrap();
        for name in ["typst", "tectonic"] {
            if let Some(found) = find_executable(name, &search_path()) {
                let to = bundled.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
                #[cfg(unix)]
                std::os::unix::fs::symlink(&found, &to).unwrap();
                #[cfg(not(unix))]
                std::fs::copy(&found, &to).unwrap();
            }
        }
        let data = dir.path().join("data");
        let paths = AppPaths::new(data.clone(), data.join("logs"), dir.path().into());
        let manifest = EngineManifest::bundled().unwrap();
        let engines = Engines::new(&paths, Some(bundled), path, &manifest);
        let toolchain = Toolchain::new(engines, &data);
        Self { dir, toolchain }
    }

    fn project(&self) -> PathBuf {
        self.dir.path().join("project")
    }

    fn cache(&self) -> PathBuf {
        self.dir.path().join("cache")
    }

    fn write(&self, rel: &str, text: &str) {
        let file = self.project().join(rel);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    fn request(&self, main: &str, engine: LatexEngine) -> CompileRequest {
        let mut request = CompileRequest::new(
            self.project(),
            main.into(),
            self.dir.path().join("build").join(main),
        );
        request.engine = engine;
        request.cache_dir = Some(self.cache());
        request
    }

    fn has(&self, program: &str) -> bool {
        let found = self.toolchain.engines.find(program).is_some();
        if !found {
            eprintln!("skipped: {program} isn't installed on this computer");
        }
        found
    }

    async fn run(&self, request: &CompileRequest) -> CompileOutcome {
        compile(&self.toolchain, request, None, &CancelToken::new()).await
    }
}

fn succeeded(outcome: &CompileOutcome) {
    assert_eq!(
        outcome.status,
        CompileStatus::Succeeded,
        "{:?}\n{}",
        outcome.error,
        outcome.log
    );
}

/// pdfTeX's "Output written on main.pdf (2 pages, …)".
fn pages(log: &str) -> Option<u32> {
    let at = log.rfind("Output written on")?;
    let rest = &log[at..];
    let open = rest.find('(')?;
    rest[open + 1..].split_whitespace().next()?.parse().ok()
}

const NOTES: &str = r"\documentclass{article}
\usepackage{amsmath}
\usepackage{xcolor}
\newcommand{\note}[1]{\textbf{#1}}
\begin{document}
\section{One}\label{one}
\note{Hello} $E = mc^2$, see Section~\ref{one}.
\newpage
\section{Two}
\begin{align} a &= b \end{align}
\end{document}
";

/// The format's state, once the make behind the first compile has finished.
async fn format_status(setup: &Setup) -> String {
    let state = setup
        .cache()
        .join("build-files/main.tex/pdflatex.format/state.json");
    for _ in 0..240 {
        if let Ok(text) = std::fs::read_to_string(&state) {
            let value: serde_json::Value = serde_json::from_str(&text).unwrap();
            return value["status"].as_str().unwrap_or_default().to_owned();
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    String::new()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_compile_starts_from_the_preamble_s_format_and_gives_the_same_pages() {
    let setup = Setup::new(search_path());
    if !setup.has("pdflatex") {
        return;
    }
    setup.write("main.tex", NOTES);
    let mut request = setup.request("main.tex", LatexEngine::PdfLatex);
    request.precompile = true;
    let first = setup.run(&request).await;
    succeeded(&first);
    assert!(!first.log.contains("starts from a format"));
    let status = format_status(&setup).await;
    if status != "ready" {
        eprintln!("skipped: no format was made here ({status:?}; is mylatexformat installed?)");
        return;
    }
    let second = setup.run(&request).await;
    succeeded(&second);
    assert!(
        second
            .log
            .contains("This compile starts from a format of the preamble"),
        "{}",
        second.log
    );
    assert_eq!(pages(&first.log), Some(2), "{}", first.log);
    assert_eq!(pages(&second.log), pages(&first.log));

    // a format pdfTeX can't load: compiled again without it, and that preamble refused from then on
    let format = setup
        .cache()
        .join("build-files/main.tex/pdflatex.format/main.fmt");
    std::fs::write(&format, "not a format").unwrap();
    let faulty = setup.run(&request).await;
    succeeded(&faulty);
    assert!(
        faulty.log.starts_with(
            "[spectrum note] The pass that started from the precompiled preamble failed"
        ),
        "{}",
        faulty.log
    );
    assert_eq!(format_status(&setup).await, "refused");
    let refused = setup.run(&request).await;
    succeeded(&refused);
    assert!(!refused.log.contains("starts from a format"));
    std::fs::remove_dir_all(setup.cache().join("build-files")).unwrap();

    // a changed preamble compiles without it
    setup.write("main.tex", &NOTES.replace("amsmath", "amssymb,amsmath"));
    let changed = setup.run(&request).await;
    succeeded(&changed);
    assert!(!changed.log.contains("starts from a format"));
    // and a draft or a compile that didn't ask never uses one
    setup.write("main.tex", NOTES);
    request.precompile = false;
    assert!(
        !setup
            .run(&request)
            .await
            .log
            .contains("starts from a format")
    );
}

/// Every `FlateDecode` stream of a PDF, unpacked, with the rest of its bytes.
fn pdf_text(pdf: &[u8]) -> Vec<u8> {
    let mut out = pdf.to_vec();
    let mut at = 0;
    while let Some(found) = pdf[at..].windows(7).position(|w| w == b"stream\n") {
        let start = at + found + 7;
        let end = pdf[start..]
            .windows(9)
            .position(|w| w == b"endstream")
            .map_or(pdf.len(), |e| start + e);
        let mut unpacked = Vec::new();
        if flate2::read::ZlibDecoder::new(&pdf[start..end])
            .read_to_end(&mut unpacked)
            .is_ok()
        {
            out.extend_from_slice(&unpacked);
        }
        at = end;
    }
    out
}

fn holds(hay: &[u8], needle: &str) -> bool {
    hay.windows(needle.len()).any(|w| w == needle.as_bytes())
}

#[tokio::test]
async fn page_colour_shows_in_the_pdf_and_the_copy_goes() {
    let setup = Setup::new(search_path());
    if !setup.has("pdflatex") {
        return;
    }
    setup.write(
        "chapters/main.tex",
        "\\documentclass{article}\n\\begin{document}\nHello \\undefinedthing\n\\end{document}\n",
    );
    let mut request = setup.request("chapters/main.tex", LatexEngine::PdfLatex);
    request.page_colour = Some("#faf7f0".into());
    let outcome = setup.run(&request).await;
    let pdf = std::fs::read(outcome.pdf.as_ref().unwrap()).unwrap();
    // 250/255, 247/255 and 240/255, ceiled to five places
    assert!(holds(&pdf_text(&pdf), "0.96863"), "{}", outcome.log);
    // the log and the diagnostics name the project's file, at its own line
    let error = outcome
        .diagnostics
        .iter()
        .find(|d| d.message.contains("Undefined control sequence"))
        .unwrap();
    assert_eq!(error.path.as_deref(), Some(Path::new("chapters/main.tex")));
    assert_eq!(error.line, Some(3));
    assert!(!outcome.log.contains("copy-"), "{}", outcome.log);
    let copies = std::fs::read_dir(setup.cache().join("page-colour")).unwrap();
    assert_eq!(copies.count(), 0);

    // without it, no colour
    request.page_colour = None;
    let plain = setup.run(&request).await;
    let pdf = std::fs::read(plain.pdf.as_ref().unwrap()).unwrap();
    assert!(!holds(&pdf_text(&pdf), "0.96863"));
}

#[tokio::test]
async fn typst_takes_the_page_colour_from_standard_input() {
    let setup = Setup::new(search_path());
    if setup.toolchain.engines.typst(None).is_none() {
        eprintln!("skipped: typst isn't installed on this computer");
        return;
    }
    setup.write("doc/main.typ", "= Hello\nSome text.\n");
    let mut request = setup.request("doc/main.typ", LatexEngine::Auto);
    request.page_colour = Some("#faf7f0".into());
    let outcome = setup.run(&request).await;
    succeeded(&outcome);
    assert!(setup.project().join("doc/main.pdf").is_file());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_warm_up_compiles_each_template_once_for_a_tectonic() {
    // a PATH with no TeX installation on it, so the built-in Tectonic is what Spectrum would use
    let setup = Setup::new(if cfg!(windows) {
        r"C:\Windows\System32".into()
    } else {
        "/usr/bin:/bin".into()
    });
    if setup.toolchain.engines.built_in("tectonic").is_none() {
        eprintln!("skipped: tectonic isn't installed on this computer");
        return;
    }
    let template = setup.dir.path().join("templates").join("plain-notes");
    std::fs::create_dir_all(&template).unwrap();
    std::fs::write(
        template.join("notes.tex"),
        "\\documentclass{article}\n\\begin{document}\nWarm.\n\\end{document}\n",
    )
    .unwrap();
    let templates = vec![(template.clone(), PathBuf::from("notes.tex"))];
    let marker = setup.dir.path().join("data/engines/tectonic-warm-up.json");

    let offline = warm_up_tectonic(
        &setup.toolchain,
        templates.clone(),
        marker.clone(),
        || async { false },
    )
    .await;
    assert_eq!(offline, WarmUpState::Idle);
    assert!(!marker.exists());

    let state = warm_up_tectonic(
        &setup.toolchain,
        templates.clone(),
        marker.clone(),
        || async { true },
    )
    .await;
    if state != WarmUpState::Ready {
        eprintln!("skipped: Tectonic couldn't compile the template here (offline?)");
        return;
    }
    let written: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&marker).unwrap()).unwrap();
    assert!(written["tectonic"].as_str().is_some_and(|v| !v.is_empty()));
    // the template itself is left as it was: the warm-up compiled a copy
    assert_eq!(std::fs::read_dir(&template).unwrap().count(), 1);
    // once done for this Tectonic and these templates, it isn't done again
    let again = warm_up_tectonic(&setup.toolchain, templates, marker, || async {
        panic!("the marker should have answered")
    })
    .await;
    assert_eq!(again, WarmUpState::Ready);
}

#[tokio::test]
async fn the_warm_up_skips_where_a_tex_installation_is_on_the_path() {
    let setup = Setup::new(search_path());
    if !setup.has("pdflatex") {
        return;
    }
    let marker = setup.dir.path().join("marker.json");
    warm_up_tectonic(
        &setup.toolchain,
        vec![(setup.project(), PathBuf::from("main.tex"))],
        marker.clone(),
        || async { panic!("no warm-up beside a TeX installation") },
    )
    .await;
    assert!(!marker.exists());
}
