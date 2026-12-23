//! Documents no one writes by hand (B-282): a table of hundreds of millions of columns, brackets hundreds deep. A
//! conversion of one ends soon, in a result or a plain message; it never hangs or takes the app down.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "tests"
)]

#[path = "support.rs"]
mod support;

use spectrum_convert::{latex_to_typst, typst_to_latex};
use std::time::{Duration, Instant};

struct Outcome {
    /// The main file of the new project, or the message the user gets.
    result: Result<String, String>,
    notes: String,
    took: Duration,
}

/// Converts `source` on a thread with the 2 MB stack Tokio's workers have. None without pandoc or Typst.
fn convert(main: &'static str, source: String) -> Option<Outcome> {
    let tools = match support::tools() {
        Ok(tools) => tools,
        Err(reason) => {
            support::skipped(&reason);
            return None;
        }
    };
    let work = move || {
        let (root, staging) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        std::fs::write(root.path().join(main), source).unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let started = Instant::now();
        let (from, to, options) = (root.path(), staging.path(), &tools.options);
        let result = runtime.block_on(async {
            if main == "main.tex" {
                latex_to_typst(from, main, to, options, &|_| {}).await
            } else {
                typst_to_latex(from, main, to, options, &|_| {}).await
            }
        });
        let took = started.elapsed();
        let read =
            |rel: &str| std::fs::read_to_string(staging.path().join(rel)).unwrap_or_default();
        Outcome {
            notes: read("conversion/notes.md"),
            result: result
                .map(|done| read(&done.main_file))
                .map_err(|e| e.to_string()),
            took,
        }
    };
    let thread = std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(work)
        .unwrap();
    Some(thread.join().unwrap())
}

/// What the user is told of a document that is refused.
fn refusal(main: &'static str, source: String) -> Option<String> {
    let out = convert(main, source)?;
    assert!(out.took < Duration::from_secs(30), "{:?}", out.took);
    Some(out.result.unwrap_err())
}

fn latex(body: &str) -> String {
    format!("\\documentclass{{article}}\n\\begin{{document}}\n{body}\n\\end{{document}}\n")
}

/// `open` n times, x, `close` n times.
fn nested(open: &str, n: usize, close: &str) -> String {
    format!("{}x{}", open.repeat(n), close.repeat(n))
}

#[test]
fn deep_nesting_is_refused() {
    let typst = [
        nested("#strong[", 100, "]"),
        nested("#block(fill: red)[", 2000, "]"),
        format!("#(1{})", "+1".repeat(5000)),
        format!("${}$", nested("sqrt(", 300, ")")),
    ];
    for source in typst {
        let Some(said) = refusal("main.typ", source) else {
            return;
        };
        assert!(said.contains("“main.typ” nests too deeply"), "{said}");
    }
    let quotes = latex(&nested("\\begin{quote}\n", 100, "\n\\end{quote}"));
    let said = refusal("main.tex", quotes).unwrap();
    assert!(said.contains("“main.tex” nests too deeply"), "{said}");
}

#[test]
fn what_nests_less_deep_converts() {
    let typst = [
        nested("#strong[", 60, "]"),
        nested("#block(fill: red)[", 60, "]"),
        format!("#(1{})", "+1".repeat(200)),
    ];
    for source in typst {
        let Some(out) = convert("main.typ", source) else {
            return;
        };
        assert!(out.result.unwrap().contains("\\begin{document}"));
    }
    for depth in [60, 95, 300, 2000] {
        let roots = latex(&format!("${}$", nested("\\sqrt{", depth, "}")));
        let out = convert("main.tex", roots).unwrap();
        assert!(out.took < Duration::from_secs(30), "{:?}", out.took);
        if depth == 60 {
            assert_eq!(out.result.unwrap().matches("sqrt(").count(), 60);
        }
    }
}

#[test]
fn a_table_too_big_is_refused() {
    let typst = [
        "#table(columns: 900000000, [a], [b])",
        "#let n = 900000000\n#table(columns: (1fr,) * n, [a], [b])",
        "#grid(columns: 900000000, [a], [b])",
        "#table(columns: 2, table.cell(rowspan: 900000000)[a], [b])",
        "#table(columns: 90, table.cell(rowspan: 9999)[a], [b])",
        "#table(columns: 900, table.cell(x: 1, y: 9999)[a], [b])",
        "#table(columns: 2, table.cell(y: 900000000)[a], [b])",
    ];
    let tex = [
        "\\begin{tabular}{*{900000000}{l}} a & b \\end{tabular}",
        "\\begin{tabular}{*{999}{*{999}{*{999}{l}}}} a & b \\end{tabular}",
    ];
    let typst = typst.map(|s| ("main.typ", s.to_owned()));
    for (main, source) in typst.into_iter().chain(tex.map(|s| ("main.tex", latex(s)))) {
        let Some(said) = refusal(main, source) else {
            return;
        };
        assert!(said.contains("too big to convert"), "{said}");
    }
}

/// Spans and rules past the table's own edges: Typst or LaTeX refuses some of these, and the notes then say so.
#[test]
fn a_span_past_the_table_ends_soon() {
    let sources = [
        (
            "main.typ",
            "#table(columns: 2, table.cell(colspan: 900000000)[a], [b])".to_owned(),
        ),
        (
            "main.tex",
            latex(
                "\\begin{tabular}{ll} \\multirow{900000000}{*}{a} & b \\\\ a & b \\\\ \\cline{1-900000000} \\end{tabular}",
            ),
        ),
        (
            "main.tex",
            latex("\\begin{multicols}{900000000} a \\end{multicols}"),
        ),
    ];
    for (main, source) in sources {
        let Some(out) = convert(main, source) else {
            return;
        };
        assert!(out.took < Duration::from_secs(30), "{:?}", out.took);
        assert!(out.result.is_err() || out.notes.contains("| Compiles |"));
    }
}

/// The notes give the date the app says it is, as after midnight in Sydney it is still yesterday in UTC.
#[test]
fn the_notes_give_the_users_own_date() {
    let Some(out) = convert("main.typ", "Words.\n".to_owned()) else {
        return;
    };
    assert!(
        out.notes.contains(" on 2026-11-29. The original project"),
        "{}",
        out.notes
    );
}
