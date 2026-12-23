//! Compile with page colour, as 2.8's `pageColourLines` and `compileColoured`: a LaTeX document is compiled from a
//! copy of its main file with a few lines before its `\documentclass` that colour the page, its log naming the
//! project's files. A copy the request already has (Jyutping's auto mode) gets the lines itself.

use std::path::{Path, PathBuf};

use super::super::files::MainFile;
use super::super::{CompileOutcome, CompileRequest, Job, LatexEngine, SourceCopy};

/// `#rrggbb`, the only colour the lines take (it goes into TeX and Typst source).
pub(crate) fn is_hex_colour(hex: &str) -> bool {
    hex.len() == 7 && hex.starts_with('#') && hex[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// Compile with page colour's lines for a LaTeX document, before its first `\documentclass` and on that line, so
/// every line stays where it was: `#rrggbb` as the page, once xcolor or color loads (as the class or the document
/// loads it, so a `\pagecolor` of the document's own comes later and wins), and beamer's normal text background,
/// which its themes set after. A document that loads neither gets xcolor at the end of its preamble. `tex` as it
/// was when there's no `\documentclass` (or `hex` isn't `#rrggbb`).
/// ponytail: needs LaTeX's hooks (2020-10); an xcolor loaded before the `\documentclass` line goes uncoloured
pub fn page_colour_lines(tex: &str, hex: &str) -> String {
    if !is_hex_colour(hex) {
        return tex.to_owned();
    }
    let Some(at) = document_class_at(tex) else {
        return tex.to_owned();
    };
    // ceiling to five places, as xcolor keeps them, so a renderer that rounds down still gets the byte. The same
    // f64 steps as 2.8's JavaScript, and f64's shortest form prints as JavaScript's does (1, 0, 0.50197)
    let rgb = [1, 3, 5]
        .iter()
        .map(|&i| {
            let byte = u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or_default();
            let ceiled = (f64::from(byte) / 255.0 * 1e5).ceil() / 1e5;
            format!("{ceiled}")
        })
        .collect::<Vec<_>>()
        .join(",");
    let lines = [
        format!(
            r"\def\spectrumpagecolour{{\definecolor{{spectrumpage}}{{rgb}}{{{rgb}}}\pagecolor{{spectrumpage}}}}"
        ),
        r"\AddToHook{package/xcolor/after}{\spectrumpagecolour}\AddToHook{package/color/after}{\spectrumpagecolour}".to_owned(),
        r"\AddToHook{class/beamer/after}{\setbeamercolor{normal text}{bg=spectrumpage}}".to_owned(),
        r"\AddToHook{begindocument/before}{\ifdefined\pagecolor\else\usepackage{xcolor}\fi}".to_owned(),
    ]
    .concat();
    format!("{}{lines}{}", &tex[..at], &tex[at..])
}

/// The file's bytes with the page colour's lines, or `None` when they change nothing. Each byte is read as one
/// character and written back as that byte, so a file that isn't UTF-8 keeps its letters.
fn coloured_file(file: &Path, hex: &str) -> Option<Vec<u8>> {
    let tex: String = std::fs::read(file)
        .ok()?
        .into_iter()
        .map(char::from)
        .collect();
    let coloured = page_colour_lines(&tex, hex);
    (coloured != tex).then(|| {
        coloured
            .chars()
            .filter_map(|c| u8::try_from(c).ok())
            .collect()
    })
}

/// Where the first `\documentclass` outside a comment starts (`\%` isn't one), as 2.8's
/// `/^((?:[^%\\\n]|\\[^\n])*?)(?=\\documentclass\b)/m` finds it.
fn document_class_at(tex: &str) -> Option<usize> {
    const NAME: &str = r"\documentclass";
    let mut line_start = 0;
    for line in tex.split_inclusive('\n') {
        let bytes = line.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            match bytes[i] {
                b'%' | b'\n' => break,
                b'\\' => {
                    let rest = &line[i..];
                    if let Some(after) = rest.strip_prefix(NAME)
                        && !after
                            .chars()
                            .next()
                            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
                    {
                        return Some(line_start + i);
                    }
                    // a backslash and the character it escapes; one at the end of the line ends it
                    match rest[1..].chars().next() {
                        Some(c) if c != '\n' => i += 1 + c.len_utf8(),
                        _ => break,
                    }
                }
                _ => i += 1,
            }
        }
        line_start += line.len();
    }
    None
}

/// The compile with the page colour's lines, or `None` when the request asks for no page colour. The document is
/// compiled from a copy in `<cache>/page-colour/copy-*` (removed after), or from the request's own copy with the
/// lines written into its main file; text the lines don't change compiles as it is.
pub(super) async fn compile_coloured(
    job: &mut Job<'_>,
    engine: LatexEngine,
    main: &MainFile,
) -> Option<CompileOutcome> {
    let request = job.request;
    let hex = request.page_colour.as_deref()?;
    let mut inner = CompileRequest {
        page_colour: None,
        ..request.clone()
    };
    let mut made: Option<PathBuf> = None;
    if let Some(copy) = &request.source_copy {
        if let Some(coloured) = coloured_file(&copy.main, hex)
            && std::fs::write(&copy.main, coloured).is_err()
        {
            tracing::warn!(file = %copy.main.display(), "couldn't colour the copy's page");
        }
    } else if let Some(coloured) = coloured_file(&main.abs, hex) {
        match write_copy(request, main, &coloured) {
            Ok(copy) => {
                made = Some(copy.root.clone());
                inner.source_copy = Some(copy);
            }
            Err(error) => {
                tracing::warn!(%error, "couldn't make the page colour's copy");
                job.note(&format!(
                    "[spectrum warning] The page colour couldn’t be added ({error}), so this compiled without it."
                ));
            }
        }
    }
    let mut coloured_job = Job {
        tools: job.tools,
        request: &inner,
        sink: std::mem::take(&mut job.sink),
        cancel: job.cancel,
    };
    let outcome = Box::pin(super::compile_document(
        &mut coloured_job,
        engine,
        main,
        None,
    ))
    .await;
    job.sink = coloured_job.sink;
    if let Some(root) = made {
        let _ = std::fs::remove_dir_all(root);
    }
    Some(outcome)
}

/// The main file's copy with the lines, in a folder of its own: without Windows' 8.3 names (`RUNNER~1`), whose `~`
/// TeX would read as a space.
fn write_copy(
    request: &CompileRequest,
    main: &MainFile,
    text: &[u8],
) -> std::io::Result<SourceCopy> {
    let parent = request.cache_dir.as_ref().map_or_else(
        || std::env::temp_dir().join("spectrum-page-colour"),
        |cache| cache.join("page-colour"),
    );
    let root = crate::paths::canonical(&super::super::files::new_dir(&parent, "copy-")?);
    let main = root.join(&main.rel);
    if let Some(dir) = main.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&main, text)?;
    Ok(SourceCopy { root, main })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINES_WHITE: &str = r"\def\spectrumpagecolour{\definecolor{spectrumpage}{rgb}{1,1,1}\pagecolor{spectrumpage}}\AddToHook{package/xcolor/after}{\spectrumpagecolour}\AddToHook{package/color/after}{\spectrumpagecolour}\AddToHook{class/beamer/after}{\setbeamercolor{normal text}{bg=spectrumpage}}\AddToHook{begindocument/before}{\ifdefined\pagecolor\else\usepackage{xcolor}\fi}";

    #[test]
    fn lines_go_before_the_documentclass_on_its_line() {
        let tex = "% a comment \\documentclass{x}\n\\documentclass{article}\n\\begin{document}\n";
        let out = page_colour_lines(tex, "#ffffff");
        assert_eq!(
            out,
            format!(
                "% a comment \\documentclass{{x}}\n{LINES_WHITE}\\documentclass{{article}}\n\\begin{{document}}\n"
            )
        );
        assert_eq!(out.lines().count(), tex.lines().count());
    }

    #[test]
    fn colour_is_ceiled_to_five_places_as_2_8_prints_it() {
        let out = page_colour_lines("\\documentclass{article}", "#80ff00");
        assert!(out.contains("{rgb}{0.50197,1,0}"), "{out}");
        let out = page_colour_lines("\\documentclass{article}", "#FAF7F0");
        // 250/255, 247/255, 240/255 ceiled
        assert!(out.contains("{rgb}{0.9804,0.96863,0.94118}"), "{out}");
    }

    #[test]
    fn an_escaped_percent_before_the_documentclass_is_no_comment() {
        let tex = "50\\% off \\documentclass{article}\n";
        let out = page_colour_lines(tex, "#000000");
        assert!(
            out.starts_with("50\\% off \\def\\spectrumpagecolour"),
            "{out}"
        );
        assert!(out.contains("{rgb}{0,0,0}"));
        assert!(out.ends_with("\\documentclass{article}\n"));
    }

    /// compile-13: Latin-1 and GBK bytes go into the copy as they are.
    #[test]
    fn a_file_that_isnt_utf_8_keeps_its_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("main.tex");
        let old = b"% caf\xe9 \xce\xc4\n\\documentclass{article}\ncaf\xe9 \xe4\xb8\xad\n";
        std::fs::write(&file, old).unwrap();
        let out = coloured_file(&file, "#ffffff").unwrap();
        let expected = [&old[..10], LINES_WHITE.as_bytes(), &old[10..]].concat();
        assert_eq!(out, expected);
        assert_eq!(coloured_file(&file, "red"), None);
    }

    #[test]
    fn beamer_gets_its_hook_and_no_documentclass_leaves_the_text() {
        let beamer = "\\documentclass{beamer}\n";
        assert!(page_colour_lines(beamer, "#ffffff").contains(r"\AddToHook{class/beamer/after}"));
        for tex in [
            "\\input{preamble}\n\\begin{document}\n",
            "% \\documentclass{article}\n",
            "\\documentclassx{article}\n",
        ] {
            assert_eq!(page_colour_lines(tex, "#ffffff"), tex);
        }
        assert_eq!(
            page_colour_lines("\\documentclass{article}", "red"),
            "\\documentclass{article}"
        );
    }
}
