//! Preview this figure and the maths preview (2.8's `figurePreview.js`): a piece of a LaTeX document compiled
//! alone with the document's preamble, cropped by the preview package, from a copy in a scratch build that writes
//! nothing into the project and keeps nothing. TeX still reads the project's files, so the piece's images and
//! `\input` files are found. 2.8 drew the maths preview with `KaTeX`; 3.0.0 compiles it the same way as a figure, so
//! the document's own packages and macros show too.

use std::path::{Path, PathBuf};

use crate::runner::files;
use crate::{
    CancelToken, CompileOutcome, CompileRequest, LatexEngine, SourceCopy, Toolchain, Trust,
};

/// The longest piece a preview compiles.
pub const PREVIEW_MAX: usize = 100_000;

/// What maths outside a LaTeX document (a Markdown file's) is compiled with.
pub const MATHS_PREAMBLE: &str =
    "\\documentclass{article}\n\\usepackage{amsmath,amssymb}\n\\begin{document}\n\\end{document}\n";

const PREVIEW_LINE: &str = "\\PassOptionsToPackage{active,tightpage}{preview}\\usepackage{preview}\\setlength\\PreviewBorder{4pt}";

/// A line without its `%` comment (`\%` isn't one).
fn without_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'%' => return &line[..i],
            _ => i += 1,
        }
    }
    line
}

/// The document for a preview: `tex`'s preamble, the preview package (active, cropped to the piece with a small
/// border), and the piece alone in its body; `None` when `tex` has no `\documentclass` or `\begin{document}` outside
/// a comment.
pub fn preview_document(tex: &str, piece: &str) -> Option<String> {
    let begin = crate::regex(r"\\begin\s*\{document\}");
    let mut class = false;
    let mut offset = 0;
    let mut at = None;
    for line in tex.split_inclusive('\n') {
        let code = without_comment(line);
        class |= code.contains("\\documentclass");
        if let Some(m) = begin.find(code) {
            at = Some(offset + m.start());
            break;
        }
        offset += line.len();
    }
    let at = at.filter(|_| class)?;
    Some(
        [
            &tex[..at],
            PREVIEW_LINE,
            "\\begin{document}",
            "\\begin{preview}",
            piece,
            "\\end{preview}",
            "\\end{document}",
            "",
        ]
        .join("\n"),
    )
}

/// An sRGB colour, each part from 0 to 1.
pub type Rgb = [f32; 3];

fn rgb(colour: Rgb) -> String {
    let [r, g, b] = colour.map(|c| format!("{:.4}", c.clamp(0., 1.)));
    format!("{r},{g},{b}")
}

/// The document for the maths preview: inline maths in `$…$`, display maths in `\[…\]`, an environment as it is,
/// with `tex`'s preamble (or [`MATHS_PREAMBLE`]); `colours` (text, page) draws it in the theme's.
pub fn maths_document(
    preamble_of: Option<&str>,
    maths: &str,
    display: bool,
    colours: Option<(Rgb, Rgb)>,
) -> Option<String> {
    let body = maths.trim();
    let piece = if body.starts_with("\\begin") {
        body.to_owned()
    } else if display {
        format!("\\[{body}\\]")
    } else {
        format!("${body}$")
    };
    let piece = match colours {
        Some((text, page)) => format!(
            "\\definecolor{{spectrumtext}}{{rgb}}{{{}}}\\definecolor{{spectrumpage}}{{rgb}}{{{}}}\\pagecolor{{spectrumpage}}\\color{{spectrumtext}}{piece}",
            rgb(text),
            rgb(page)
        ),
        None => piece,
    };
    let document = preview_document(preamble_of.unwrap_or(MATHS_PREAMBLE), &piece)?;
    Some(match colours {
        // xcolor, unless the document loads it (or color) itself
        Some(_) => document.replacen(
            PREVIEW_LINE,
            &format!(
                "\\AddToHook{{begindocument/before}}{{\\ifdefined\\pagecolor\\else\\usepackage{{xcolor}}\\fi}}{PREVIEW_LINE}"
            ),
            1,
        ),
        None => document,
    })
}

/// Compiles a preview `document` made from the project's `main_rel`, from a copy of it beside which TeX looks first
/// (`<out_dir>-copy`), in `out_dir`. A scratch build: no kept files, no PDF beside the source, no `SyncTeX`; confined
/// on a Mac however the project is trusted. The PDF is in `out_dir` until the next preview.
pub async fn compile_preview(
    toolchain: &Toolchain,
    root: &Path,
    main_rel: &Path,
    document: &str,
    engine: LatexEngine,
    out_dir: &Path,
    cancel: &CancelToken,
) -> CompileOutcome {
    if document.len() > PREVIEW_MAX + 200_000 {
        return CompileOutcome::failed(
            engine.name(),
            spectrum_core::notice_text(spectrum_core::notices::compile::Key::TooLongToPreview),
            String::new(),
        );
    }
    let copy_root = files::sibling(out_dir, "-copy");
    let main = copy_root.join(main_rel);
    let written = files::fresh_dir(&copy_root).and_then(|()| {
        if let Some(dir) = main.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(&main, document).map_err(|e| e.to_string())
    });
    if let Err(error) = written {
        return CompileOutcome::failed(engine.name(), error, String::new());
    }
    let mut request = CompileRequest::new(
        root.to_path_buf(),
        main_rel.to_path_buf(),
        out_dir.to_path_buf(),
    );
    request.engine = engine;
    request.trust = Trust::Normal;
    request.source_copy = Some(SourceCopy {
        root: copy_root.clone(),
        main: main.clone(),
    });
    let outcome = crate::compile(toolchain, &request, None, cancel).await;
    let _ = std::fs::remove_dir_all(&copy_root);
    outcome
}

/// Where a preview's build goes in the project's cache.
pub fn preview_dir(cache_dir: &Path, kind: &str) -> PathBuf {
    cache_dir.join("preview").join(kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_piece_takes_the_body_s_place() {
        let tex = "\\documentclass{article}\n% \\begin{document} not this one\n\\usepackage{tikz}\n\\begin{document}\nHello\n\\end{document}\n";
        let doc = preview_document(tex, "\\begin{tikzpicture}\\end{tikzpicture}").unwrap();
        assert!(doc.starts_with(
            "\\documentclass{article}\n% \\begin{document} not this one\n\\usepackage{tikz}\n\n\\Pass"
        ));
        assert!(
            doc.contains(
                "\\begin{preview}\n\\begin{tikzpicture}\\end{tikzpicture}\n\\end{preview}"
            )
        );
        assert!(!doc.contains("Hello"));
        assert!(preview_document("\\begin{document}", "x").is_none());
        assert!(preview_document("% \\documentclass{article}\n\\begin{document}", "x").is_none());
        assert!(
            preview_document("\\documentclass{article}\n50\\% \\begin{document}", "x").is_some()
        );
    }

    #[test]
    fn maths_is_wrapped_and_coloured() {
        let inline = maths_document(None, "x^2", false, None).unwrap();
        assert!(inline.contains("\\begin{preview}\n$x^2$\n\\end{preview}"));
        assert!(inline.contains("amsmath"));
        let display = maths_document(None, " \\frac12 ", true, None).unwrap();
        assert!(display.contains("\\[\\frac12\\]"));
        let env = maths_document(None, "\\begin{align*}a&=b\\end{align*}", true, None).unwrap();
        assert!(env.contains("\n\\begin{align*}a&=b\\end{align*}\n"));
        let coloured =
            maths_document(None, "y", false, Some(([1., 1., 1.], [0.1, 0.1, 0.1]))).unwrap();
        assert!(coloured.contains("{rgb}{1.0000,1.0000,1.0000}"));
        assert!(coloured.contains("\\usepackage{xcolor}\\fi}\\PassOptionsToPackage"));
    }
}
