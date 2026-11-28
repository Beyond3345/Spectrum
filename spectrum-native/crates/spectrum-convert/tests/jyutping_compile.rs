//! 2.8.1's `jyutping-compile.test.js`, compile parts: auto mode's copy and the preview compiled by a real XeLaTeX
//! with `xeCJK`, Spectrum's xjyutping (`vendor/xjyutping`) and the bundled Noto fonts. Each test passes with
//! "skipped: <reason>" when those aren't here. XeLaTeX runs directly with `TEXINPUTS` set: wiring the search paths
//! into spectrum-compile is its session 3d's.

#![allow(clippy::unwrap_used, reason = "test helpers outside #[test] functions")]

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::json;
use spectrum_convert::jyutping::{
    JyutpingDocument, JyutpingEngine, JyutpingSetting, jyutping_document, jyutping_search,
    preview_document, project_paths, write_auto_copy,
};

const MAIN: &str = "\\documentclass{article}\n\\begin{document}\n我哋去銀行。\n\n\\begin{verbatim}\nverbatim 行 { stays\n\\end{verbatim}\nSome \\verb|50%| text.\n\\input{chapters/one}\n校長喺學校長大。\n\\end{document}\n";
const CHAPTER: &str = "\\section{一章}\n行路返屋企。\n";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn xelatex() -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    dirs.push(PathBuf::from("/Library/TeX/texbin"));
    let exe = if cfg!(windows) {
        "xelatex.exe"
    } else {
        "xelatex"
    };
    dirs.into_iter().map(|d| d.join(exe)).find(|p| p.is_file())
}

/// The bundled fonts: `SPECTRUM_FONTS_DIR`, or `src-tauri/resources/fonts/cjk` in this checkout or one above it
/// (a worktree sits inside the main checkout).
fn fonts_dir() -> Option<PathBuf> {
    let has = |d: &Path| d.join("NotoSerifTC-Regular.otf").is_file();
    if let Some(dir) = std::env::var_os("SPECTRUM_FONTS_DIR").map(PathBuf::from) {
        return has(&dir).then_some(dir);
    }
    repo()
        .ancestors()
        .map(|a| a.join("src-tauri/resources/fonts/cjk"))
        .find(|d| has(d))
}

/// XeLaTeX, its folder (for kpsewhich) and the fonts, or why the test is skipped.
fn ready() -> Result<(PathBuf, PathBuf), String> {
    let xe = xelatex().ok_or("needs xelatex")?;
    let kpsewhich = xe.with_file_name(if cfg!(windows) {
        "kpsewhich.exe"
    } else {
        "kpsewhich"
    });
    let found = Command::new(&kpsewhich)
        .args(["xeCJK.sty", "standalone.cls", "varwidth.sty"])
        .output()
        .map_err(|e| format!("needs kpsewhich: {e}"))?;
    if String::from_utf8_lossy(&found.stdout)
        .lines()
        .filter(|l| !l.trim().is_empty())
        .count()
        != 3
    {
        return Err("needs xeCJK, standalone and varwidth".into());
    }
    let fonts = fonts_dir().ok_or("needs the bundled fonts (node scripts/desktop.mjs fonts)")?;
    Ok((xe, fonts))
}

macro_rules! ready_or_skip {
    () => {
        match ready() {
            Ok(r) => r,
            Err(reason) => {
                eprintln!("skipped: {reason}");
                return;
            }
        }
    };
}

/// Runs XeLaTeX on `main` in `out`, with `tex` before TeX's own inputs; its log file's text, and whether it passed.
fn run(xe: &Path, main: &Path, out: &Path, tex: &[PathBuf]) -> (String, bool) {
    let mut paths: Vec<PathBuf> = tex.to_vec();
    paths.push(PathBuf::new()); // the empty entry: TeX's own
    let texinputs: OsString = std::env::join_paths(paths).unwrap();
    let status = Command::new(xe)
        .args([
            "-interaction=nonstopmode",
            "-file-line-error",
            "-synctex=1",
            "-halt-on-error",
        ])
        .arg(main)
        .current_dir(out)
        .env("TEXINPUTS", &texinputs)
        // XeTeX finds a font named by its file on these
        .env("OPENTYPEFONTS", &texinputs)
        .env("TTFONTS", &texinputs)
        .output()
        .unwrap();
    let stem = main.file_stem().unwrap().to_str().unwrap();
    let log = fs::read(out.join(format!("{stem}.log")))
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    (log, status.status.success())
}

fn flat(log: &str) -> String {
    log.replace("\r\n", "").replace('\n', "")
}

/// A project with `files`, auto mode's copy of it compiled; the log (with the project's paths) and whether it passed.
fn compile_auto(
    files: &[(&str, &str)],
    setting: &serde_json::Value,
) -> Option<(String, bool, PathBuf, tempfile::TempDir)> {
    let (xe, fonts) = ready().ok()?;
    let tmp = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(tmp.path()).unwrap().join("project");
    for (file, text) in files {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let main = root.join("main.tex");
    let setting = JyutpingSetting::from_value(setting).unwrap();
    let Some(JyutpingDocument::Auto(doc)) = jyutping_document(&root, &main, Some(&setting)) else {
        panic!("auto mode applies");
    };
    let copy = write_auto_copy(
        &root,
        &main,
        &doc,
        JyutpingEngine::Xelatex,
        &tmp.path().join("cache"),
        &fonts,
    )
    .unwrap();
    let search = jyutping_search(None, &repo().join("vendor/xjyutping"), &fonts);
    let mut tex = vec![copy.root.clone()];
    tex.extend(search.tex);
    let (log, ok) = run(&xe, &copy.main, &root, &tex);
    let mapped = project_paths(&log, &copy.root, &root);
    fs::remove_dir_all(&copy.root).unwrap();
    Some((mapped, ok, root, tmp))
}

#[test]
fn xelatex_auto_mode_reads_the_readings_with_spectrums_xjyutping_and_the_log_names_the_projects_files()
 {
    ready_or_skip!();
    let (log, ok, root, _tmp) = compile_auto(
        &[("main.tex", MAIN), ("chapters/one.tex", CHAPTER)],
        &json!({ "mode": "auto", "options": { "debug": true }, "cjkFont": "bundled:noto-serif-tc" }),
    )
    .unwrap();
    assert!(ok, "{log}");
    let log = flat(&log);
    assert!(log.contains("銀ngan4:w行hong4:w"), "{log}");
    assert!(log.contains("行haang4:w路lou6:w"));
    assert!(log.contains("校haau6:w長zoeng2:w"));
    // the package that was loaded is Spectrum's
    let vendor = fs::canonicalize(repo().join("vendor/xjyutping")).unwrap();
    assert!(
        log.contains(&format!("{}/xjyutping.sty", vendor.display()))
            || log.contains("vendor/xjyutping/xjyutping.sty"),
        "{log}"
    );
    // the copy's paths aren't in the log: the project's are
    assert!(!log.contains("/cache/jyutping-"));
    assert!(log.contains(&format!("{}/chapters/one.tex", root.display())));
    assert!(root.join("main.pdf").is_file());
    assert_eq!(fs::read_to_string(root.join("main.tex")).unwrap(), MAIN);
}

// TeX reads a scope whole before typesetting it, so an error in it is reported on the line that ends the scope
#[test]
fn an_error_in_auto_modes_copy_points_at_the_projects_file_on_the_line_that_ends_its_paragraph() {
    ready_or_skip!();
    let (log, _, root, _tmp) = compile_auto(
        &[
            ("main.tex", MAIN),
            (
                "chapters/one.tex",
                "\\section{一章}\n行路\\undefinedcommand 返屋企。\n",
            ),
        ],
        &json!({ "mode": "auto" }),
    )
    .unwrap();
    assert!(
        flat(&log).contains(&format!(
            "{}/chapters/one.tex:2: Undefined control sequence",
            root.display()
        )),
        "{log}"
    );
}

#[test]
fn auto_mode_compiles_included_chapters_and_a_beamer_deck_with_a_fragile_frame() {
    ready_or_skip!();
    let book = "\\documentclass{report}\n\\begin{document}\n前言\n\\include{chapters/one}\n\\include{chapters/two}\n\\end{document}\n";
    let (log, ok, _, _tmp) = compile_auto(
        &[
            ("main.tex", book),
            ("chapters/one.tex", CHAPTER),
            ("chapters/two.tex", "\\chapter{二}\n校長喺學校長大。\n"),
        ],
        &json!({ "mode": "auto", "options": { "debug": true } }),
    )
    .unwrap();
    assert!(ok, "{log}");
    assert!(flat(&log).contains("行haang4:w路lou6:w"));
    assert!(flat(&log).contains("校haau6:w長zoeng2:w"));
    let deck = "\\documentclass{beamer}\n\\begin{document}\n\\begin{frame}{標題}\n銀行\n\\begin{itemize}\n\\item<2-> 行路\n\\end{itemize}\n\\end{frame}\n\\begin{frame}[fragile]\n\\begin{verbatim}\nx % y\n\\end{verbatim}\n\\end{frame}\n\\end{document}\n";
    let (log, ok, _, _tmp) =
        compile_auto(&[("main.tex", deck)], &json!({ "mode": "auto" })).unwrap();
    assert!(ok, "{log}");
}

#[test]
fn auto_mode_leaves_a_document_without_chinese_as_it_is() {
    let tmp = tempfile::tempdir().unwrap();
    let main = tmp.path().join("main.tex");
    fs::write(
        &main,
        "\\documentclass{article}\n\\begin{document}\nHello.\n\\end{document}\n",
    )
    .unwrap();
    let setting = JyutpingSetting::from_value(&json!({ "mode": "auto" })).unwrap();
    assert_eq!(jyutping_document(tmp.path(), &main, Some(&setting)), None);
}

#[test]
fn the_preview_compiles_to_a_pdf() {
    let (xe, fonts) = ready_or_skip!();
    let tmp = tempfile::tempdir().unwrap();
    let doc = preview_document(
        "我哋去銀行，行路返屋企。",
        &serde_json::from_value(json!({ "fancy": true })).unwrap(),
        "bundled:noto-serif-tc",
        JyutpingEngine::Auto,
    )
    .unwrap();
    let main = tmp.path().join("preview.tex");
    fs::write(&main, doc).unwrap();
    let mut tex = jyutping_search(None, &repo().join("vendor/xjyutping"), &fonts).tex;
    tex.push(fonts.clone()); // the preamble names the bundled font by its file, found on TeX's paths
    let (log, ok) = run(&xe, &main, tmp.path(), &tex);
    assert!(ok, "{log}");
    assert_eq!(
        &fs::read(tmp.path().join("preview.pdf")).unwrap()[..5],
        b"%PDF-"
    );
}
