//! 2.8's `exportTypst`: a .typ document as PDF/A-2b, PDF/UA-1, PNG or SVG pages, or HTML, made in a build folder
//! of its own so the project and its PDF stay as they are.

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

use super::super::command::DEFAULT_LIMIT;
use super::super::files::{self, Kind};
use super::{CompileRequest, Toolchain, coloured_source, common_args, font_args, setup};
use crate::process::{self, LogSink, Spawn};
use crate::{CancelToken, Diagnostic, Severity, parse_typst_diagnostics};

const ALT_TEXT_HINT: &str = "\nHint: PDF/UA-1 needs alt text on every image and equation, inline ones too: image(\"…\", alt: \"…\"), figure(…, alt: \"…\") for a drawing, #math.equation(alt: \"…\", $ … $)";

/// What Export offers for a Typst document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypstExport {
    /// PDF/A-2b, for archiving.
    PdfA,
    /// PDF/UA-1, the accessible PDF: every image and equation needs alt text.
    PdfUa,
    /// One PNG a page.
    Png,
    /// One SVG a page.
    Svg,
    /// Typst's experimental HTML.
    Html,
}

impl TypstExport {
    fn extension(self) -> &'static str {
        match self {
            Self::PdfA | Self::PdfUa => "pdf",
            Self::Png => "png",
            Self::Svg => "svg",
            Self::Html => "html",
        }
    }

    /// PNG and SVG make one file a page.
    fn per_page(self) -> bool {
        matches!(self, Self::Png | Self::Svg)
    }

    fn flags(self) -> &'static [&'static str] {
        match self {
            Self::PdfA => &["--pdf-standard", "a-2b"],
            Self::PdfUa => &["--pdf-standard", "ua-1"],
            Self::Html => &["--features", "html"],
            Self::Png | Self::Svg => &[],
        }
    }
}

/// An export's result.
#[derive(Debug, Clone, Default)]
pub struct ExportOutcome {
    /// The file written into `out`: `<doc>.<ext>`, or `<doc>-<ext>.zip` of the pages when PNG or SVG made several.
    pub file: Option<PathBuf>,
    /// Every error and warning, at its place in the project as a compile's are (for Logs and the editor's marks).
    pub diagnostics: Vec<Diagnostic>,
    pub log: String,
    /// What to tell the user when no file was written: the first error's place and message.
    pub error: Option<String>,
}

impl ExportOutcome {
    fn failed(error: impl Into<String>) -> Self {
        Self {
            error: Some(error.into()),
            ..Self::default()
        }
    }
}

/// Typst's arguments for an export to `output` (a page pattern for PNG and SVG).
fn export_args(
    common: Vec<OsString>,
    format: TypstExport,
    input: &Path,
    output: &Path,
) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec!["compile".into()];
    args.extend(common);
    args.extend(format.flags().iter().map(OsString::from));
    args.push(input.into());
    args.push(output.into());
    args
}

/// The reason a failed export gives: the first error's place (`maths.typ:2: …`, and how many more), else an error
/// with no place in the source (a PDF standard the document breaks, a flag an older Typst lacks).
fn failure(diagnostics: &mut [Diagnostic], log: &str) -> String {
    for d in diagnostics.iter_mut() {
        if d.severity == Severity::Error && d.message.to_lowercase().contains("missing alt text") {
            d.message.push_str(ALT_TEXT_HINT);
        }
    }
    let errors: Vec<&Diagnostic> = diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    let where_ = match errors.first() {
        Some(first) => {
            let path = first
                .path
                .as_deref()
                .map(crate::paths::to_slash)
                .unwrap_or_default();
            let message = first.message.split("\nHint:").next().unwrap_or_default();
            format!("{path}:{}: {message}", first.line.unwrap_or(0))
        }
        None => log
            .lines()
            .find(|l| l.to_lowercase().contains("error"))
            .map_or_else(
                || "Typst made nothing to export.".to_owned(),
                |l| crate::regex(r"(?i)^error:\s*").replace(l, "").into_owned(),
            ),
    };
    if errors.len() > 1 {
        format!("{where_} (and {} more, in Logs)", errors.len() - 1)
    } else {
        where_
    }
}

/// The pages as one zip, each deflated under its own name.
fn zip_pages(pages: &[PathBuf], target: &Path) -> std::io::Result<()> {
    let mut zip = zip::ZipWriter::new(std::fs::File::create(target)?);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for page in pages {
        let name = page
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        zip.start_file(name, options)
            .map_err(std::io::Error::other)?;
        zip.write_all(&std::fs::read(page)?)?;
    }
    zip.finish().map_err(std::io::Error::other)?;
    Ok(())
}

/// Exports the request's .typ main file into the folder `out` (made if needed), with the request's Typst, inputs
/// and page colour (HTML has no pages to colour). Its build folder is `<out_dir>-export`, emptied first and
/// removed after.
pub async fn export_typst(
    toolchain: &Toolchain,
    request: &CompileRequest,
    format: TypstExport,
    out: &Path,
    cancel: &CancelToken,
) -> ExportOutcome {
    let root = request.project_root.as_path();
    let main = match files::main_file(root, &request.main_file) {
        Ok(main) => main,
        Err(error) => return ExportOutcome::failed(error),
    };
    if !matches!(files::kind_of(&main.abs), Kind::Typst) {
        return ExportOutcome::failed("Choose a Typst document.");
    }
    let (executable, env) = match setup(toolchain, request) {
        Ok(found) => found,
        Err(error) => return ExportOutcome::failed(error),
    };
    let build = files::sibling(&request.out_dir, "-export");
    if let Err(error) = files::fresh_dir(&build) {
        return ExportOutcome::failed(error);
    }
    let outcome = export_in(
        &build,
        &main,
        format,
        out,
        &executable,
        &env,
        toolchain,
        request,
        cancel,
    )
    .await;
    let _ = std::fs::remove_dir_all(&build);
    outcome
}

#[allow(clippy::too_many_arguments, reason = "the export's parts, once")]
async fn export_in(
    build: &Path,
    main: &files::MainFile,
    format: TypstExport,
    out: &Path,
    executable: &Path,
    env: &process::Env,
    toolchain: &Toolchain,
    request: &CompileRequest,
    cancel: &CancelToken,
) -> ExportOutcome {
    let root = request.project_root.as_path();
    let base = main.base();
    let extension = format.extension();
    let output = build.join(if format.per_page() {
        format!("{base}-{{0p}}.{extension}")
    } else {
        format!("{base}.{extension}")
    });
    let colour = (format != TypstExport::Html)
        .then_some(request.page_colour.as_deref())
        .flatten();
    let source = coloured_source(main, colour);
    let input = if source.is_some() {
        PathBuf::from("-")
    } else {
        main.abs.clone()
    };
    let common = common_args(
        root,
        font_args(root, &toolchain.typst_fonts),
        &request.typst_inputs,
    );
    let mut sink = LogSink::new(None);
    let exit = process::run(
        Spawn {
            program: executable,
            args: export_args(common, format, &input, &output),
            cwd: main.dir(),
            env,
            limit: DEFAULT_LIMIT,
            stdin: source.map(String::into_bytes),
            profile: None,
        },
        &mut sink,
        cancel,
    )
    .await;
    let log = std::mem::take(&mut sink.log);
    let exit = match exit {
        Ok(exit) => exit,
        Err(err) => return ExportOutcome::failed(format!("Typst isn’t available: {err}")),
    };
    let mut diagnostics = parse_typst_diagnostics(&log, root, main.dir());
    let failed = |error: String, diagnostics: Vec<Diagnostic>, log: String| ExportOutcome {
        file: None,
        diagnostics,
        log,
        error: Some(error),
    };
    if exit.stopped {
        return failed("The export was stopped.".into(), diagnostics, log);
    }
    if exit.timed_out {
        return failed(
            "The export took too long and was stopped.".into(),
            diagnostics,
            log,
        );
    }
    let mut made: Vec<PathBuf> = std::fs::read_dir(build)
        .map(|dir| dir.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    made.sort();
    if exit.code != Some(0) || made.is_empty() {
        let error = failure(&mut diagnostics, &log);
        return failed(error, diagnostics, log);
    }
    let written = std::fs::create_dir_all(out).and_then(|()| {
        if let [one] = made.as_slice() {
            let target = out.join(format!("{base}.{extension}"));
            files::replace_file(&target, |to| std::fs::copy(one, to).map(drop)).map(|()| target)
        } else {
            let target = out.join(format!("{base}-{extension}.zip"));
            files::replace_file(&target, |to| zip_pages(&made, to)).map(|()| target)
        }
    });
    match written {
        Ok(file) => ExportOutcome {
            file: Some(file),
            diagnostics,
            log,
            error: None,
        },
        Err(e) => failed(
            format!("The export couldn’t be saved in {}: {e}", out.display()),
            diagnostics,
            log,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DiagnosticKind;

    fn strings(args: Vec<OsString>) -> Vec<String> {
        args.into_iter().map(|a| a.into_string().unwrap()).collect()
    }

    #[test]
    fn export_arguments_match_2_8() {
        let common = common_args(Path::new("/p"), Vec::new(), &[]);
        assert_eq!(
            strings(export_args(
                common.clone(),
                TypstExport::PdfUa,
                Path::new("/p/main.typ"),
                Path::new("/b/main.pdf")
            )),
            [
                "compile",
                "--root",
                "/p",
                "--diagnostic-format",
                "short",
                "--pdf-standard",
                "ua-1",
                "/p/main.typ",
                "/b/main.pdf"
            ]
        );
        assert_eq!(TypstExport::PdfA.flags(), ["--pdf-standard", "a-2b"]);
        assert_eq!(TypstExport::Html.flags(), ["--features", "html"]);
        assert!(TypstExport::Png.flags().is_empty() && TypstExport::Svg.per_page());
        assert!(!TypstExport::Html.per_page());
    }

    fn error(line: u32, message: &str) -> Diagnostic {
        Diagnostic {
            path: Some(PathBuf::from("maths.typ")),
            line: Some(line),
            column: Some(4),
            severity: Severity::Error,
            message: message.into(),
            kind: DiagnosticKind::Typst,
            context: None,
        }
    }

    #[test]
    fn a_failure_names_the_first_place_and_hints_alt_text() {
        let mut found = vec![
            error(2, "PDF/UA-1 error: missing alt text"),
            error(2, "PDF/UA-1 error: missing alt text"),
        ];
        assert_eq!(
            failure(&mut found, ""),
            "maths.typ:2: PDF/UA-1 error: missing alt text (and 1 more, in Logs)"
        );
        assert!(found[1].message.contains("\nHint: PDF/UA-1 needs alt text"));
        assert_eq!(
            failure(&mut [], "error: PDF/UA-1 error: missing document title\n"),
            "PDF/UA-1 error: missing document title"
        );
        assert_eq!(failure(&mut [], ""), "Typst made nothing to export.");
    }
}
