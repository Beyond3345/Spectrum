//! `compile` and `get_log`: the agent's own compiles of the project as it has changed it, into its run's folder.
//! Nothing is written into the project or the copy, and a draft is compiled with no shell escape.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use spectrum_compile::{
    CompileRequest, CompileStatus, LatexEngine, MarkdownEngine, Severity, Toolchain, Trust,
};
use tokio_util::sync::CancellationToken;

use super::project::{DocKind, main_file, pattern};
use crate::workspace::agent_hidden;

/// What a run's tools read for each call, which Spectrum leaves in the run's folder as `context.json` for the
/// tools server: the main file, the compile choices and the open to-dos.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ToolContext {
    pub main_file: Option<String>,
    pub engine: Option<String>,
    pub typst_version: Option<String>,
    pub markdown_engine: Option<String>,
    pub todos: Vec<Value>,
}

impl ToolContext {
    /// A run folder's `context.json`; the defaults when there is none or it cannot be read.
    pub fn read(state: &Path) -> Self {
        std::fs::read(state.join("context.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn engine(&self) -> &str {
        self.engine
            .as_deref()
            .filter(|e| !e.is_empty())
            .unwrap_or("auto")
    }
}

pattern!(TEX_START, r"^This is [A-Za-z-]*TeX, Version ");
pattern!(
    FILE_LINE,
    r"^(?:\./)?[^\s:]+\.(?:tex|sty|cls|bib|bbl):\d+: "
);
pattern!(TYPST_ERROR, r"^(?:\S*\.typ|<stdin>):\d+:\d+: error: ");
pattern!(UNDEFINED, r"(?:Citation|Reference) .* undefined");

/// `file:line: message` for each error in a log (of its last pass, for a LaTeX log of several), how many
/// warnings it has, and the citations and references it calls undefined.
pub fn log_errors(log: &str) -> Value {
    // TeX breaks its lines at 79 characters
    let mut all: Vec<String> = Vec::new();
    let mut carry = String::new();
    for line in log.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        carry.push_str(line);
        if line.chars().count() != 79 {
            all.push(std::mem::take(&mut carry));
        }
    }
    if !carry.is_empty() {
        all.push(carry);
    }
    // a LaTeX log holds every pass of the compile, and a citation or reference undefined in the first is often
    // found by the last: how the document stands is what the last pass says
    let last = all
        .iter()
        .rposition(|line| TEX_START.is_match(line))
        .filter(|at| *at > 0)
        .unwrap_or(0);
    let lines = &all[last..];
    let mut errors: Vec<String> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if errors.len() >= 50 {
            break;
        }
        if FILE_LINE.is_match(line) {
            errors.push(line.strip_prefix("./").unwrap_or(line).to_owned());
        } else if TYPST_ERROR.is_match(line) {
            errors.push(line.trim().to_owned());
        } else if line.starts_with("! ") {
            let next = lines.get(i + 1).filter(|l| l.starts_with("l."));
            errors.push(next.map_or_else(|| line.clone(), |next| format!("{line} {next}")));
        } else if line.starts_with("error: ") {
            errors.push(line.clone());
        }
    }
    let warnings = lines.iter().filter(|l| l.contains("Warning:")).count();
    let undefined: Vec<&str> = lines
        .iter()
        .filter(|l| UNDEFINED.is_match(l))
        .map(|l| l.trim())
        .take(50)
        .collect();
    json!({ "errors": errors, "warnings": warnings, "undefined": undefined })
}

/// What a compile found, its own errors first: the compile's one-line failure only when the log named none.
pub fn build_errors(result: &Value) -> Vec<String> {
    let errors: Vec<String> = result["errors"]
        .as_array()
        .map(|all| {
            all.iter()
                .filter_map(|e| e.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    if errors.is_empty() {
        result["error"]
            .as_str()
            .map(|e| vec![e.to_owned()])
            .unwrap_or_default()
    } else {
        errors
    }
}

/// How a compile went, for its card: a first line that says it ("builds", "2 errors"), then what it found.
pub(crate) fn build_shown(result: &Value) -> String {
    let errors = build_errors(result);
    let missing: Vec<String> = result["undefined"]
        .as_array()
        .map(|all| {
            all.iter()
                .filter_map(|e| e.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let few = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let head = if result["ok"] != true {
        if errors.is_empty() {
            "it did not build".to_owned()
        } else {
            few(errors.len(), "error", "errors")
        }
    } else if missing.is_empty() {
        "builds".to_owned()
    } else {
        format!(
            "builds, with {}",
            few(
                missing.len(),
                "undefined citation or reference",
                "undefined citations or references"
            )
        )
    };
    std::iter::once(head)
        .chain(errors)
        .chain(missing)
        .take(21)
        .collect::<Vec<_>>()
        .join("\n")
}

/// One compile, and where it goes.
pub struct CompileJob<'a> {
    pub toolchain: &'a Toolchain,
    /// The project as the agent has it.
    pub root: &'a Path,
    /// The run's folder: the build, the last log, `context.json`.
    pub state: &'a Path,
    pub context: &'a ToolContext,
    /// A file to compile in place of the main one.
    pub main: Option<&'a str>,
    /// A LaTeX engine in place of the project's.
    pub engine: Option<&'a str>,
    /// The document's `sys.inputs` (a Typst diagram told it stands alone).
    pub typst_inputs: Vec<(String, String)>,
    pub cancel: &'a CancellationToken,
}

/// What [`compile`] gives: the tool's answer, and where the PDF is (which only an agent that reads files by
/// path is told).
#[derive(Debug, Clone, PartialEq)]
pub struct Built {
    pub answer: Value,
    pub pdf: Option<PathBuf>,
}

/// Compiles into the run's folder, with the Typst version and Markdown PDF engine Spectrum chose; its log is
/// kept for `get_log`.
pub async fn compile(job: CompileJob<'_>) -> Built {
    let failed = |error: &str| Built {
        answer: json!({ "ok": false, "error": error }),
        pdf: None,
    };
    if job.main.is_some_and(agent_hidden) {
        return failed("This path is not available to the agent.");
    }
    let Some(file) = job
        .main
        .map(str::to_owned)
        .or_else(|| main_file(job.root, job.context.main_file.as_deref()))
    else {
        return failed("This project has no LaTeX, Typst or Markdown document.");
    };
    if let Err(e) = std::fs::create_dir_all(job.state) {
        return failed(&e.to_string());
    }
    let mut request = CompileRequest::new(
        job.root.to_path_buf(),
        PathBuf::from(&file),
        job.state.join("build"),
    );
    request.engine =
        LatexEngine::from_name(job.engine.unwrap_or(job.context.engine())).unwrap_or_default();
    request.trust = Trust::Untrusted;
    request.typst_version.clone_from(&job.context.typst_version);
    request.typst_inputs = job.typst_inputs;
    if job.context.markdown_engine.as_deref() == Some("typst") {
        request.markdown_engine = MarkdownEngine::Typst;
    }
    // Stop ends the compile running
    let token = spectrum_compile::CancelToken::new();
    let outcome = tokio::select! {
        outcome = spectrum_compile::compile(job.toolchain, &request, None, &token) => outcome,
        () = job.cancel.cancelled() => {
            token.cancel();
            return failed("Stopped by the user before this finished.");
        }
    };
    let log = if outcome.log.is_empty() {
        outcome.error.clone().unwrap_or_default()
    } else {
        outcome.log.clone()
    };
    let _ = std::fs::write(job.state.join("last.log"), &log);
    let stem = Path::new(&file)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let pdf = outcome.pdf.as_ref().and_then(|built| {
        let kept = job.state.join(format!("{stem}.pdf"));
        std::fs::copy(built, &kept).ok().map(|_| kept)
    });
    let mut found = log_errors(&log);
    let kind = DocKind::of(&file).unwrap_or(DocKind::Latex);
    let at = |d: &spectrum_compile::Diagnostic| {
        let path = d
            .path
            .as_ref()
            .map_or_else(|| file.clone(), |p| super::drafts::slashed(p));
        match (d.line, d.column) {
            (Some(line), Some(column)) if kind == DocKind::Typst => {
                format!("{path}:{line}:{column}: error: {}", d.message)
            }
            (Some(line), _) => format!("{path}:{line}: {}", d.message),
            _ => format!("{path}: {}", d.message),
        }
    };
    let own: Vec<String> = outcome
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .take(50)
        .map(at)
        .collect();
    // a Markdown document's log names lines of the file pandoc generated, which the agent never wrote, and
    // Typst's diagnostics carry the lines of the project's own files: the compile's own stand in for the log's
    if (kind == DocKind::Markdown || outcome.engine == "typst") && !own.is_empty() {
        found["errors"] = json!(own);
    }
    let _ = std::fs::write(job.state.join("last.json"), found.to_string());
    let mut answer = Map::new();
    answer.insert(
        "ok".into(),
        json!(outcome.status == CompileStatus::Succeeded),
    );
    answer.insert("mainFile".into(), json!(file));
    answer.insert("engine".into(), json!(outcome.engine));
    if let Some(error) = &outcome.error {
        answer.insert("error".into(), json!(error));
    }
    if let Value::Object(found) = found {
        answer.extend(found);
    }
    Built {
        answer: Value::Object(answer),
        pdf,
    }
}

/// The last compile's errors, its undefined citations and references, and the end of its log.
pub fn get_log(state: &Path) -> Value {
    let Ok(log) = std::fs::read_to_string(state.join("last.log")) else {
        return json!({ "note": "Nothing has been compiled in this session yet. Call compile first." });
    };
    // as compile answered, which for a Markdown document is not what the log alone says
    let saved = std::fs::read(state.join("last.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    let mut found = saved
        .filter(Value::is_object)
        .unwrap_or_else(|| log_errors(&log));
    let tail: String = log
        .chars()
        .rev()
        .take(4000)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    found["tail"] = json!(tail);
    found
}

/// What a compile needs of this computer, shared by every turn.
pub type SharedToolchain = Arc<Toolchain>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_reader_takes_the_last_pass_and_says_each_error_with_its_line() {
        let wrapped = format!("{}\nrest of the line", "x".repeat(79));
        let log = format!(
            "This is pdfTeX, Version 3.14\nLaTeX Warning: Citation `old' on page 1 undefined on input line 3.\n./main.tex:9: Undefined control sequence.\nThis is pdfTeX, Version 3.14\n./sec/intro.tex:12: Undefined control sequence.\n! Missing $ inserted.\nl.14 a_b\nLaTeX Warning: Reference `fig:x' on page 2 undefined on input line 7.\nmain.typ:3:1: error: unknown variable: foo\nerror: file not found\n{wrapped}\n"
        );
        let found = log_errors(&log);
        assert_eq!(
            found["errors"],
            json!([
                "sec/intro.tex:12: Undefined control sequence.",
                "! Missing $ inserted. l.14 a_b",
                "main.typ:3:1: error: unknown variable: foo",
                "error: file not found"
            ])
        );
        assert_eq!(found["warnings"], 1);
        assert_eq!(
            found["undefined"],
            json!(["LaTeX Warning: Reference `fig:x' on page 2 undefined on input line 7."])
        );
        assert_eq!(
            build_shown(&json!({ "ok": true, "errors": [], "undefined": [] })),
            "builds"
        );
        assert_eq!(
            build_shown(&json!({ "ok": false, "errors": ["a.tex:1: x", "a.tex:2: y"] })),
            "2 errors\na.tex:1: x\na.tex:2: y"
        );
        assert_eq!(
            build_shown(&json!({ "ok": false, "error": "No TeX." })),
            "1 error\nNo TeX."
        );
        assert_eq!(
            build_shown(&json!({ "ok": true, "undefined": ["Citation x undefined"] })),
            "builds, with 1 undefined citation or reference\nCitation x undefined"
        );
    }

    #[test]
    fn get_log_answers_as_the_compile_did_and_says_when_nothing_was_compiled() {
        let dir = tempfile::tempdir().unwrap();
        assert!(
            get_log(dir.path())["note"]
                .as_str()
                .unwrap()
                .contains("Call compile first")
        );
        std::fs::write(dir.path().join("last.log"), "! Emergency stop.\n").unwrap();
        assert_eq!(get_log(dir.path())["errors"], json!(["! Emergency stop."]));
        std::fs::write(
            dir.path().join("last.json"),
            r#"{"errors":["main.md:9: no"],"warnings":2,"undefined":[]}"#,
        )
        .unwrap();
        let found = get_log(dir.path());
        assert_eq!(
            (found["errors"].clone(), found["tail"].clone()),
            (json!(["main.md:9: no"]), json!("! Emergency stop.\n"))
        );
        std::fs::write(
            dir.path().join("context.json"),
            r#"{"mainFile":"paper.tex","engine":"xelatex","todos":[{"text":"a"}]}"#,
        )
        .unwrap();
        let context = ToolContext::read(dir.path());
        assert_eq!(
            (
                context.main_file.as_deref(),
                context.engine(),
                context.todos.len()
            ),
            (Some("paper.tex"), "xelatex", 1)
        );
        assert_eq!(ToolContext::read(&dir.path().join("none")).engine(), "auto");
    }
}
