//! The compiles a conversion runs: a picture or the converted document, with spectrum-compile, as
//! 2.8's `compileFolder` and `compileTypst` (scratch builds) ran them, and Typst's own count of what
//! a document holds (`typst eval`).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;
use spectrum_compile::{
    CancelToken, CompileRequest, CompileStatus, LatexEngine, Severity, Toolchain,
};

use crate::ConvertError;

/// What a conversion compiles with.
#[derive(Debug, Clone)]
pub struct ConvertOptions {
    pub toolchain: Toolchain,
    /// The LaTeX engine pictures compile with (LaTeX to Typst), or that checks the LaTeX made
    /// (Typst to LaTeX).
    pub engine: LatexEngine,
    /// The app's default Typst, which the new project (pinning none) compiles with; "" for the
    /// built-in one.
    pub typst_version: String,
    /// Where the bundled CJK fonts are, for the LaTeX a check compiles.
    pub font_dirs: Vec<PathBuf>,
}

/// A scratch compile's result: the PDF's bytes when there is one, and what went wrong.
#[derive(Debug, Clone, Default)]
pub(crate) struct Compiled {
    pub ok: bool,
    pub pdf: Option<Vec<u8>>,
    pub log: String,
    pub error: Option<String>,
    /// (severity "error" or "warning", message, project file, line)
    pub diagnostics: Vec<(String, String, Option<String>, Option<usize>)>,
}

/// Compiles `main` (project-relative) of the project at root, in a build folder of its own, and
/// writes nothing into root, as 2.8's scratch builds did. `inputs`: Typst's `sys.inputs`.
pub(crate) async fn compile_scratch(
    options: &ConvertOptions,
    root: &Path,
    main: &str,
    engine: LatexEngine,
    inputs: &[(&str, &str)],
) -> Compiled {
    let build = match tempfile::Builder::new()
        .prefix("spectrum-convert-build-")
        .tempdir()
    {
        Ok(dir) => dir,
        Err(err) => {
            return Compiled {
                error: Some(format!("No build folder: {err}")),
                ..Compiled::default()
            };
        }
    };
    let beside = root.join(main).with_extension("pdf");
    let existed = beside.exists();
    let mut request = CompileRequest::new(
        root.to_path_buf(),
        PathBuf::from(main),
        build.path().join("out"),
    );
    request.engine = engine;
    request.font_dirs.clone_from(&options.font_dirs);
    request.typst_version =
        (!options.typst_version.is_empty()).then(|| options.typst_version.clone());
    request.typst_inputs = inputs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    let outcome =
        spectrum_compile::compile(&options.toolchain, &request, None, &CancelToken::new()).await;
    // the copy beside the source is the compile's, not the project's
    if let Some(copy) = &outcome.pdf_copy
        && !existed
    {
        let _ = std::fs::remove_file(copy);
    }
    let pdf = outcome.pdf.as_ref().and_then(|p| std::fs::read(p).ok());
    for dir in [
        format!("{}-tmp", build.path().join("out").display()),
        format!("{}-md", build.path().join("out").display()),
    ] {
        let _ = std::fs::remove_dir_all(dir);
    }
    Compiled {
        ok: outcome.status == CompileStatus::Succeeded && pdf.is_some(),
        pdf,
        log: outcome.log,
        error: outcome.error,
        diagnostics: outcome
            .diagnostics
            .into_iter()
            .map(|d| {
                (
                    match d.severity {
                        Severity::Error => "error".to_owned(),
                        Severity::Warning => "warning".to_owned(),
                    },
                    d.message,
                    d.path.map(|p| p.to_string_lossy().replace('\\', "/")),
                    d.line.map(|l| l as usize),
                )
            })
            .collect(),
    }
}

/// Typst's own count of a compiled document: each label found, the numbered block equations and
/// each figure's kind.
#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct TypstFound {
    #[serde(default)]
    pub labels: Vec<(String, usize)>,
    pub equations: usize,
    pub figures: Vec<String>,
}

/// Typst's view of the document main (project-relative) of the project at root, or None when it
/// can't be had. names: the labels to look for.
pub(crate) async fn typst_query(
    options: &ConvertOptions,
    root: &Path,
    main: &str,
    names: &[String],
) -> Option<TypstFound> {
    let typst = options.toolchain.engines.typst(None)?;
    let list: Vec<String> = names.iter().map(|n| crate::js::json_string(n)).collect();
    let query = [
        "(".to_owned(),
        format!(
            "  labels: ({}{}).map(n => (n, query(label(n)).len())),",
            list.join(", "),
            if names.len() == 1 { "," } else { "" }
        ),
        "  equations: query(math.equation.where(block: true)).filter(e => e.numbering != none).len(),".to_owned(),
        "  figures: query(figure).map(f => if type(f.kind) == str { f.kind } else { repr(f.kind) }),".to_owned(),
        ")".to_owned(),
    ]
    .join("\n");
    let mut command = tokio::process::Command::new(typst);
    command
        .args(["eval", "--in"])
        .arg(root.join(main))
        .arg("--root")
        .arg(root)
        .args(["--format", "json", &query])
        .current_dir(root)
        .env(
            "TYPST_PACKAGE_CACHE_PATH",
            &options.toolchain.typst_packages,
        )
        .kill_on_drop(true);
    no_window(&mut command);
    let output = tokio::time::timeout(Duration::from_secs(60), command.output())
        .await
        .ok()?
        .ok()?;
    if !output.status.success() {
        return None;
    }
    serde_json::from_slice(&output.stdout).ok()
}

/// Windows' `CREATE_NO_WINDOW` for a child process.
pub(crate) fn no_window(command: &mut tokio::process::Command) {
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    #[cfg(not(windows))]
    let _ = command;
}

// ─── pandoc ───

const PANDOC_MISSING: &str =
    "Converting needs pandoc. Download it from Settings › Engines › Markdown.";

/// pandoc's version check: the downloaded pandoc (or one on the PATH), at least the version its
/// Typst writer needs.
pub(crate) async fn pandoc_for(options: &ConvertOptions) -> Result<PathBuf, ConvertError> {
    let executable = options
        .toolchain
        .engines
        .pandoc()
        .ok_or_else(|| ConvertError::Refused(PANDOC_MISSING.into()))?;
    let version = spectrum_compile::version_of(&executable)
        .await
        .ok_or_else(|| ConvertError::Refused(PANDOC_MISSING.into()))?;
    let manifest = spectrum_compile::EngineManifest::bundled()
        .map_err(|e| ConvertError::Tool(e.to_string()))?;
    if !spectrum_compile::at_least(&version, &manifest.pandoc.minimum.typst) {
        return Err(ConvertError::Refused(format!(
            "This pandoc ({version}) is too old for converting. Download pandoc {} from Settings › Engines › Markdown.",
            manifest.pandoc.release.version
        )));
    }
    Ok(executable)
}

/// Run Pandoc in its sandbox with piped input and output, keeping diagnostics separate.
pub(crate) async fn pandoc(
    executable: &Path,
    input: &str,
    args: &[&str],
    work: &Path,
) -> Result<String, ConvertError> {
    use tokio::io::AsyncWriteExt;
    let mut command = tokio::process::Command::new(executable);
    command
        .args(args)
        .arg("--sandbox")
        .current_dir(work)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    no_window(&mut command);
    let failed = |log: &str| {
        let first = log.trim().lines().next().unwrap_or("").to_owned();
        ConvertError::Tool(if first.is_empty() {
            "pandoc couldn’t read the document.".to_owned()
        } else {
            format!("pandoc couldn’t read the document: {first}")
        })
    };
    let mut child = command.spawn().map_err(|e| failed(&e.to_string()))?;
    let stdin = child.stdin.take();
    let (written, output) = tokio::join!(
        async move {
            if let Some(mut stdin) = stdin {
                stdin.write_all(input.as_bytes()).await?;
            }
            Ok::<_, std::io::Error>(())
        },
        child.wait_with_output()
    );
    let output = output.map_err(|e| failed(&e.to_string()))?;
    if !output.status.success() {
        let log = String::from_utf8_lossy(&output.stderr);
        return Err(if log.trim().is_empty() {
            failed(&String::from_utf8_lossy(&output.stdout))
        } else {
            failed(&log)
        });
    }
    written.map_err(|e| failed(&e.to_string()))?;
    String::from_utf8(output.stdout).map_err(|e| failed(&e.to_string()))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt as _;

    #[tokio::test]
    async fn pandoc_does_not_need_an_output_file() {
        let temp = tempfile::tempdir().unwrap();
        let executable = temp.path().join("pandoc");
        // Reject output-file arguments even on a writable volume, so the test does not need
        // to exhaust disk space. stderr is deliberately non-empty to exercise pipe separation.
        std::fs::write(
            &executable,
            "#!/bin/sh\n[ \"$#\" -eq 1 ] && [ \"$1\" = --sandbox ] || exit 1\nprintf 'warning\\n' >&2\nexec /bin/cat\n",
        )
        .unwrap();
        std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o700)).unwrap();
        let input = "écriture\n".repeat(16_384);
        assert_eq!(
            pandoc(&executable, &input, &[], temp.path()).await.unwrap(),
            input
        );
        assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 1);
    }
}
