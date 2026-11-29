//! The Jyutping settings' preview: a line of text with the options and font, as a document to compile. The compile
//! (with the engine `JyutpingEngine::name`, one at a time, a PDF made past an error not counting) and its cache
//! are the compile crate's; this gives it the document and the cache key.

use std::fmt::Write;
use std::path::Path;

use sha2::{Digest, Sha256};

use super::options::{JyutpingEngine, JyutpingOptions};
use super::preamble::jyutping_preamble;
use super::service::XjyutpingSource;
use super::{JyutpingError, js_trim, slashed, utf16_len};

/// The longest text the preview takes, in characters as 2.8 counted them (UTF-16 units).
pub const MAX_PREVIEW_TEXT: usize = 500;

/// Plain text for a TeX argument, keeping every character literal (2.8's `escapeTexText`).
pub(crate) fn escape_tex_text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '\\' => out.push_str("\\textbackslash{}"),
            '^' => out.push_str("\\textasciicircum{}"),
            '~' => out.push_str("\\textasciitilde{}"),
            '{' | '}' | '$' | '&' | '%' | '#' | '_' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

/// What's wrong with the preview's text, or `None`.
pub fn preview_problem(text: &str) -> Option<String> {
    if js_trim(text).is_empty() {
        return Some("Type some Chinese to preview.".to_owned());
    }
    (utf16_len(text) > MAX_PREVIEW_TEXT)
        .then(|| format!("The preview takes up to {MAX_PREVIEW_TEXT} characters."))
}

/// The preview's document: the text (escaped, control characters dropped) in a jyutpingscope, with the preamble the
/// editor would write.
pub fn preview_document(
    text: &str,
    options: &JyutpingOptions,
    cjk_font: &str,
    engine: JyutpingEngine,
) -> Result<String, JyutpingError> {
    let clean: String = text
        .chars()
        .filter(|&c| !matches!(c, '\u{0}'..='\u{8}' | '\u{b}'..='\u{1f}' | '\u{7f}'))
        .collect();
    let body: Vec<String> = clean.split('\n').map(escape_tex_text).collect();
    let doc = [
        "\\documentclass[varwidth=14cm,border=6pt]{standalone}",
        "\\begin{document}",
        "\\begin{jyutpingscope}",
        &body.join("\n"),
        "\\end{jyutpingscope}",
        "\\end{document}",
        "",
    ]
    .join("\n");
    jyutping_preamble(&doc, options, cjk_font, engine, false)
}

/// The preview's cache key: the same inputs (and the same package) give the PDF made last time.
pub fn preview_cache_key(
    text: &str,
    options: &JyutpingOptions,
    cjk_font: &str,
    engine: JyutpingEngine,
    source: &XjyutpingSource,
    tex_folder: Option<&Path>,
) -> String {
    let inputs = serde_json::json!([
        text,
        options,
        cjk_font,
        engine,
        slashed(&source.dir),
        source.version,
        tex_folder.and_then(slashed).unwrap_or_default(),
    ]);
    Sha256::digest(inputs.to_string().as_bytes()).iter().fold(
        String::with_capacity(64),
        |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        },
    )
}
