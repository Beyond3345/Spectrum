//! 2.8.1's `editor/jyutping.check.ts`, and the sheet's stored setting.

use serde_json::json;

use super::super::*;
use super::opts;

#[test]
fn defaults_are_dropped_and_text_trimmed() {
    let clean = clean_options(&opts(
        json!({ "ratio": "0.45", "vsep": " 1.2em ", "format": "", "fancy": false, "lazy": "all", "script": "auto", "align": "centre" }),
    ));
    assert_eq!(
        clean.as_value(),
        json!({ "vsep": "1.2em", "lazy": "all", "align": "centre" })
    );
}

#[test]
fn loads_xjyutping_with_options_commented_out_and_in_a_list() {
    assert!(loads_xjyutping("\\usepackage[fancy]{xjyutping}"));
    assert!(!loads_xjyutping("% \\usepackage{xjyutping}\n"));
    assert!(loads_xjyutping("\\usepackage{ctex,xjyutping}"));
}

/// The document after the wrap, with `|` at the cursor.
fn apply(doc: &str, from: usize, to: usize, kind: WrapKind) -> String {
    let w = jyutping_wrap(doc, from, to, kind);
    let out = format!("{}{}{}", &doc[..w.from], w.insert, &doc[w.to..]);
    format!("{}|{}", &out[..w.cursor], &out[w.cursor..])
}

#[test]
fn wraps_in_star_or_scope() {
    // byte offsets: 我哋 is 6 bytes
    assert_eq!(
        apply("a 我哋 b", 2, 8, WrapKind::Star),
        "a \\xjyutping*{我哋}| b"
    );
    assert_eq!(apply("a  b", 2, 2, WrapKind::Star), "a \\xjyutping*{|} b");
    assert_eq!(
        apply("x\n我哋\ny", 2, 9, WrapKind::Scope),
        "x\n\\begin{jyutpingscope}\n我哋\n\\end{jyutpingscope}|\ny"
    );
    assert_eq!(
        apply("x 我哋 y", 2, 8, WrapKind::Scope),
        "x \n\\begin{jyutpingscope}\n我哋\n\\end{jyutpingscope}|\n y"
    );
    // Insert scope at cursor
    assert_eq!(
        apply("x\n\n", 2, 2, WrapKind::Scope),
        "x\n\\begin{jyutpingscope}\n|\n\\end{jyutpingscope}\n"
    );
}

#[test]
fn auto_pdflatex_and_tectonic_compile_with_xelatex_never_the_built_in_tectonic() {
    for engine in ["auto", "pdflatex", "tectonic"] {
        let line = jyutping_engine_line(engine);
        assert!(
            line.contains("XeLaTeX") && !line.contains("or the built-in Tectonic"),
            "{engine}"
        );
    }
    assert_eq!(jyutping_engine_line("lualatex"), "Compiles with LuaLaTeX");
}

#[test]
fn the_sheet_stores_nothing_when_off_with_the_defaults() {
    assert_eq!(
        stored_setting(
            JyutpingMode::Off,
            &opts(json!({ "ratio": "0.45" })),
            None,
            false
        ),
        None
    );
    let simplified = stored_setting(
        JyutpingMode::Auto,
        &opts(json!({ "script": "simplified" })),
        None,
        false,
    )
    .unwrap();
    assert_eq!(simplified.cjk_font.as_deref(), Some(DEFAULT_FONTS.sc));
    let typed = stored_setting(
        JyutpingMode::Manual,
        &JyutpingOptions::default(),
        Some(" Songti TC "),
        true,
    )
    .unwrap();
    assert_eq!(typed.cjk_font.as_deref(), Some("Songti TC"));
    assert_eq!(XJYUTPING_COMMANDS[0], ("xjyutping*", "{}"));
    assert!(JYUTPING_SAMPLE.chars().any(|c| c == '銀'));
}
