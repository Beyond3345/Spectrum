//! The package source, the setting a compile uses, and auto mode's copy on disk.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::json;

use super::super::*;

fn vendor() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../vendor/xjyutping")
}

#[test]
fn info_names_spectrums_package_and_for_a_folder_without_it_why_it_isnt_used() {
    let tmp = tempfile::tempdir().unwrap();
    let source = xjyutping_source(Some(tmp.path()), &vendor());
    assert_eq!(source.source, SourceKind::Bundled);
    let version = source.version.unwrap();
    assert_eq!(
        version
            .split('.')
            .filter(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
            .count(),
        3,
        "{version}"
    );
    assert!(
        source
            .folder_problem
            .unwrap()
            .contains("doesn’t have xjyutping.sty, xjyutping.lua")
    );
    assert_eq!(DEFAULT_FONTS.tc, "bundled:noto-serif-tc");
    assert_eq!(DEFAULT_FONTS.sc, "bundled:noto-serif-sc");
    assert_eq!(bundled_fonts(tmp.path()).len(), 0);
    assert_eq!(
        folder_problem(Path::new("relative")).as_deref(),
        Some("This folder doesn’t exist.")
    );
    // the user's folder, when it holds the package, comes first
    let search = jyutping_search(Some(&vendor()), &vendor(), tmp.path());
    assert_eq!(search.tex.len(), 2);
    assert_eq!(
        jyutping_search(None, &vendor(), tmp.path()).tex,
        vec![vendor()]
    );
}

#[test]
fn an_explicit_setting_wins_scratch_means_none_else_the_projects() {
    let auto = json!({ "mode": "auto" });
    let off = json!({ "mode": "off" });
    let mode = |s: Option<JyutpingSetting>| s.map(|s| s.mode);
    assert_eq!(
        mode(resolve_setting(Some(Some(&off)), false, Some(&auto))),
        Some(JyutpingMode::Off)
    );
    assert_eq!(mode(resolve_setting(Some(None), false, Some(&auto))), None);
    assert_eq!(mode(resolve_setting(None, true, Some(&auto))), None);
    assert_eq!(
        mode(resolve_setting(None, false, Some(&auto))),
        Some(JyutpingMode::Auto)
    );
    assert_eq!(
        mode(resolve_setting(
            None,
            false,
            Some(&json!({ "mode": "auto", "cjkFont": "x}" }))
        )),
        None
    );
}

#[test]
fn auto_modes_copy_holds_the_main_file_and_its_chapters_at_their_paths() {
    let tmp = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(tmp.path()).unwrap().join("project");
    fs::create_dir_all(root.join("chapters")).unwrap();
    let main = root.join("main.tex");
    fs::write(&main, "\\documentclass{article}\n\\begin{document}\nHello\n\\input{chapters/one}\n\\end{document}\n").unwrap();
    fs::write(root.join("chapters/one.tex"), "行路\n\\input{../outside}\n").unwrap();
    let setting =
        JyutpingSetting::from_value(&json!({ "mode": "auto", "cjkFont": "bundled:noto-sans-tc" }))
            .unwrap();

    let Some(JyutpingDocument::Auto(doc)) = jyutping_document(&root, &main, Some(&setting)) else {
        panic!("auto mode applies: a chapter holds Chinese");
    };
    assert_eq!(doc.files.len(), 1);
    assert!(jyutping_document(&root, &main, None).is_none());

    let base = tmp.path().join("cache");
    let copy = write_auto_copy(
        &root,
        &main,
        &doc,
        JyutpingEngine::Xelatex,
        &base,
        Path::new("/fonts"),
    )
    .unwrap();
    assert!(
        copy.root
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("jyutping-")
    );
    assert_eq!(copy.main, copy.root.join("main.tex"));
    let written = fs::read_to_string(&copy.main).unwrap();
    assert_eq!(written.split('\n').count(), 6);
    assert!(written.contains("[Path={/fonts/},BoldFont=NotoSansTC-Bold.otf]\\usepackage{xjyutping}\\begin{document}\\begin{jyutpingscope}"));
    assert!(
        fs::read_to_string(copy.root.join("chapters/one.tex"))
            .unwrap()
            .starts_with("\\begin{jyutpingscope}行路")
    );
    // the project's files are as they were
    assert_eq!(
        fs::read_to_string(root.join("chapters/one.tex")).unwrap(),
        "行路\n\\input{../outside}\n"
    );

    // a document that loads xjyutping itself
    fs::write(&main, "\\usepackage{luatexja-fontspec}\n\\usepackage{xjyutping}\n\\begin{document}\n行\n\\end{document}\n").unwrap();
    assert_eq!(
        jyutping_document(&root, &main, Some(&setting)),
        Some(JyutpingDocument::Loads { lua: true })
    );
}

/// compile-13: a chapter that isn't UTF-8 goes into the copy with its own bytes.
#[test]
fn auto_modes_copy_keeps_bytes_that_arent_utf_8() {
    let tmp = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(tmp.path()).unwrap().join("project");
    fs::create_dir_all(&root).unwrap();
    let main = root.join("main.tex");
    let text = "\\documentclass{article}\n\\begin{document}\n行路\n\\input{old}\n\\end{document}\n";
    fs::write(&main, text).unwrap();
    fs::write(root.join("old.tex"), b"caf\xe9 \xce\xc4\n").unwrap();
    let setting = JyutpingSetting::from_value(&json!({ "mode": "auto" })).unwrap();
    let Some(JyutpingDocument::Auto(doc)) = jyutping_document(&root, &main, Some(&setting)) else {
        panic!("auto mode applies");
    };
    let copy = write_auto_copy(
        &root,
        &main,
        &doc,
        JyutpingEngine::Xelatex,
        &tmp.path().join("cache"),
        Path::new("/fonts"),
    )
    .unwrap();
    let old = fs::read(copy.root.join("old.tex")).unwrap();
    assert!(
        old.windows(7).any(|w| w == b"caf\xe9 \xce\xc4"),
        "{}",
        old.escape_ascii()
    );
}

#[test]
fn the_preview_cache_key_follows_its_inputs() {
    let source = xjyutping_source(None, &vendor());
    let key = |text: &str| {
        preview_cache_key(
            text,
            &JyutpingOptions::default(),
            "",
            JyutpingEngine::Auto,
            &source,
            None,
        )
    };
    assert_eq!(key("行").len(), 64);
    assert_eq!(key("行"), key("行"));
    assert_ne!(key("行"), key("路"));
}
