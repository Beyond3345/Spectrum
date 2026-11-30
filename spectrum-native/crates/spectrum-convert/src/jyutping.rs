//! xjyutping (Cantonese Jyutping above Chinese characters) in a LaTeX document, ported from 2.8.1's
//! `latex/jyutping.js`, `services/jyutpingService.js`, `routes/jyutping.js` and the editor's `jyutping.ts`: the
//! project setting's checks, the preamble lines the editor writes, auto mode's copy of a document (every line where
//! it was), the search paths a compile adds, the log's paths and the settings' preview document.
//!
//! Offsets are byte offsets into UTF-8 text (2.8's were UTF-16 indices); lengths that 2.8 checks against a limit
//! (120, 500, 5 MB) are counted in UTF-16 units as it counted them.

mod editor;
mod fonts;
mod log;
mod options;
mod preamble;
mod preview;
mod scan;
mod service;
mod transform;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

pub use editor::{
    JYUTPING_SAMPLE, Wrap, WrapKind, XJYUTPING_COMMANDS, XJYUTPING_ENVIRONMENTS, clean_options,
    default_cjk_font, jyutping_engine_line, jyutping_wrap, stored_setting,
};
pub use fonts::{
    BUNDLED_FONTS, BundledFont, DEFAULT_FONTS, DefaultFonts, FontFile, bundled_fonts, font_line,
};
pub use log::project_paths;
pub use options::{
    JyutpingEngine, JyutpingMode, JyutpingOptions, JyutpingSetting, Lazy, MAX_TEXT, is_cjk_font,
    jyutping_defaults, jyutping_problem, options_problem, package_options,
    preamble_request_problem, request_problem,
};
pub use preamble::{
    CjkKind, auto_additions, cjk_kind, has_chinese, jyutping_preamble, loads_xjyutping,
};
pub use preview::{MAX_PREVIEW_TEXT, preview_cache_key, preview_document, preview_problem};
pub use scan::{BodyInput, body_inputs};
pub use service::{
    AutoCopy, AutoDocument, JyutpingDocument, JyutpingSearch, SourceKind, XJYUTPING_FILES,
    XjyutpingSource, folder_problem, jyutping_document, jyutping_search, resolve_setting,
    write_auto_copy, xjyutping_source,
};
pub use transform::{Role, jyutping_transform};

#[derive(Debug, thiserror::Error)]
pub enum JyutpingError {
    #[error("This document has no \\begin{{document}}, so its preamble can’t be changed.")]
    NoBeginDocument,
    #[error("{} isn’t inside the project.", .0.display())]
    OutsideProject(PathBuf),
    #[error("Couldn’t write the Jyutping copy of the project: {0}")]
    Io(#[from] std::io::Error),
}

/// One of this module's constant patterns (each is compiled by the tests).
pub(crate) fn re(pattern: &str) -> regex::Regex {
    regex::Regex::new(pattern).unwrap_or_else(|e| unreachable!("a constant pattern: {e}"))
}

/// JavaScript's `String.prototype.trim`: Unicode spaces, line ends and the BOM.
pub(crate) fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

/// A string's length as JavaScript counts it.
pub(crate) fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// A path as TeX reads it, with `/`; `None` when it isn't UTF-8.
pub(crate) fn slashed(path: &Path) -> Option<String> {
    let s = path.to_str()?;
    Some(if std::path::MAIN_SEPARATOR == '/' {
        s.to_owned()
    } else {
        s.replace(std::path::MAIN_SEPARATOR, "/")
    })
}
