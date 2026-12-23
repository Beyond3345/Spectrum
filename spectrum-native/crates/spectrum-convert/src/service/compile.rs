//! The compiles a conversion runs: a picture or the converted document, with spectrum-compile, as
//! 2.8's `compileFolder` and `compileTypst` (scratch builds) ran them, and Typst's own count of what
//! a document holds (`typst eval`).

use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;
use serde::Deserialize;
use spectrum_compile::{
    CancelToken, CompileRequest, CompileStatus, LatexEngine, Severity, Toolchain,
};

use spectrum_core::notices::convert::Key as K;
use spectrum_core::{notice_fill, notice_text};

use crate::ConvertError;
use crate::js::regex;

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
    /// The user's own date, `2026-11-29`, which the notes give. The record keeps the time in UTC.
    pub today: String,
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

/// Why there is no PDF, as a message of the checks.
pub(crate) fn no_pdf(compiled: &Compiled) -> super::CheckMessage {
    super::CheckMessage {
        severity: "error".to_owned(),
        message: compiled
            .error
            .clone()
            .unwrap_or_else(|| "No PDF was produced.".to_owned()),
        file: None,
        line: None,
    }
}

// ─── pandoc ───

/// pandoc gave up on a file of the document, with what it said of it. Where it says it is goes:
/// that is a place in the text Spectrum made for it, not in the file.
pub(crate) fn pandoc_failed(log: &str, file: Option<&str>) -> ConvertError {
    static PLACE: LazyLock<Regex> = LazyLock::new(|| regex(r"^.*\(line \d+, column \d+\):$|^\^$"));
    let lines: Vec<&str> = log
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !PLACE.is_match(line) && !line.contains("SPX"))
        .take(4)
        .collect();
    let why = match lines.join(", ") {
        said if said.is_empty() => log.trim().lines().next().unwrap_or("").to_owned(),
        said => said,
    };
    ConvertError::Tool(match file {
        _ if why.is_empty() => notice_text(K::PandocCouldntRead).to_owned(),
        Some(file) => notice_fill(K::PandocCouldntReadFile, &[("file", &file), ("why", &why)]),
        None => notice_fill(K::PandocCouldntReadWhy, &[("why", &why)]),
    })
}

/// pandoc's version check: the downloaded pandoc (or one on the PATH), at least the version its
/// Typst writer needs.
pub(crate) async fn pandoc_for(options: &ConvertOptions) -> Result<PathBuf, ConvertError> {
    let executable = options
        .toolchain
        .engines
        .pandoc()
        .ok_or_else(|| ConvertError::refused(K::PandocMissing))?;
    let version = spectrum_compile::version_of(&executable)
        .await
        .ok_or_else(|| ConvertError::refused(K::PandocMissing))?;
    let manifest = spectrum_compile::EngineManifest::bundled()
        .map_err(|e| ConvertError::Tool(e.to_string()))?;
    if !spectrum_compile::at_least(&version, &manifest.pandoc.minimum.typst) {
        let wanted = &manifest.pandoc.release.version;
        return Err(ConvertError::refused_with(
            K::PandocTooOld,
            &[("version", &version), ("wanted", wanted)],
        ));
    }
    Ok(executable)
}

/// How long pandoc may read one file. A thesis takes seconds; tables or roots 30 deep would take hours, as pandoc
/// reads each level twice.
const PANDOC_LIMIT: Duration = Duration::from_secs(60);

/// Run Pandoc in its sandbox with piped input and output, keeping diagnostics separate. file: the
/// document's file the input was made from. It is stopped after [`PANDOC_LIMIT`].
pub(crate) async fn pandoc(
    executable: &Path,
    input: &str,
    args: &[&str],
    work: &Path,
    file: &str,
) -> Result<String, ConvertError> {
    within(
        PANDOC_LIMIT,
        file,
        run_pandoc(executable, input, args, work, file),
    )
    .await
}

/// `reading` of `file`, dropped, and pandoc with it, when `limit` is over.
async fn within(
    limit: Duration,
    file: &str,
    reading: impl Future<Output = Result<String, ConvertError>>,
) -> Result<String, ConvertError> {
    tokio::time::timeout(limit, reading)
        .await
        .unwrap_or_else(|_| {
            Err(ConvertError::Tool(notice_fill(
                K::PandocTooSlow,
                &[("file", &file)],
            )))
        })
}

async fn run_pandoc(
    executable: &Path,
    input: &str,
    args: &[&str],
    work: &Path,
    file: &str,
) -> Result<String, ConvertError> {
    use tokio::io::AsyncWriteExt;
    let pandoc_failed = |log: &str| pandoc_failed(log, Some(file));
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
    let mut child = command.spawn().map_err(|e| pandoc_failed(&e.to_string()))?;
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
    let output = output.map_err(|e| pandoc_failed(&e.to_string()))?;
    if !output.status.success() {
        let log = String::from_utf8_lossy(&output.stderr);
        return Err(if log.trim().is_empty() {
            pandoc_failed(&String::from_utf8_lossy(&output.stdout))
        } else {
            pandoc_failed(&log)
        });
    }
    written.map_err(|e| pandoc_failed(&e.to_string()))?;
    String::from_utf8(output.stdout).map_err(|e| pandoc_failed(&e.to_string()))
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
            pandoc(&executable, &input, &[], temp.path(), "main.tex")
                .await
                .unwrap(),
            input
        );
        assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 1);
    }

    // B-282: nothing stopped a pandoc that never ends
    #[tokio::test]
    async fn a_pandoc_that_never_ends_is_stopped() {
        let temp = tempfile::tempdir().unwrap();
        let (executable, pid) = (temp.path().join("pandoc"), temp.path().join("pid"));
        let script = format!("#!/bin/sh\necho $$ > '{}'\nexec sleep 600\n", pid.display());
        std::fs::write(&executable, script).unwrap();
        std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o700)).unwrap();
        let reading = run_pandoc(&executable, "x", &[], temp.path(), "a.tex");
        let said = within(Duration::from_secs(2), "a.tex", reading).await;
        assert!(said.unwrap_err().to_string().contains("“a.tex”"));
        let pid = std::fs::read_to_string(pid).unwrap();
        let running = || {
            let mut ps = std::process::Command::new("ps");
            ps.args(["-o", "stat=", "-p", pid.trim()]);
            let said = String::from_utf8(ps.output().unwrap().stdout).unwrap();
            !said.trim().is_empty() && !said.starts_with('Z')
        };
        for _ in 0..50 {
            if !running() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("pandoc still runs");
    }

    // B-177: only "Error at (line 4, column 1):" was kept, a line of the text made for pandoc
    #[test]
    fn a_pandoc_failure_names_the_file_and_the_reason() {
        let said = |log: &str, file| pandoc_failed(log, file).to_string();
        assert_eq!(
            said(
                "Error at (line 3, column 2):\nunexpected end of input\nexpecting \\end{tabular}\n\n ^\n",
                Some("parts/one.tex")
            ),
            "pandoc couldn’t read “parts/one.tex”: unexpected end of input, expecting \\end{tabular}"
        );
        assert_eq!(
            said("No such file\n", None),
            "pandoc couldn’t read the document: No such file"
        );
        assert_eq!(
            said("\n", Some("a.tex")),
            "pandoc couldn’t read the document."
        );
    }

    #[test]
    fn a_compile_that_stops_without_a_message_says_why() {
        let compiled = Compiled {
            error: Some("Typst stopped after 60 s.".to_owned()),
            ..Compiled::default()
        };
        assert_eq!(no_pdf(&compiled).message, "Typst stopped after 60 s.");
        assert_eq!(no_pdf(&compiled).severity, "error");
    }
}
