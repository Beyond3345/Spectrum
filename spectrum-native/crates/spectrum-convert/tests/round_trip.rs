//! 2.8.1's `convert.test.js` round trips (the conversion design's phase 4): each house template
//! and stress document there and back with the conversion record, ending as it began, and the
//! route that makes a new project. Each skips with "skipped: <reason>" when pandoc, Typst or a
//! LaTeX with Biber isn't here.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::case_sensitive_file_extension_comparisons,
    reason = "tests, whose file names are the fixtures' own"
)]

#[path = "support.rs"]
mod support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use spectrum_convert::{
    Checks, Conversion, ConvertOptions, Target, convert_project, latex_to_typst, typst_to_latex,
};

fn re(p: &str) -> Regex {
    Regex::new(p).unwrap()
}

fn quiet(_: &str) {}

/// One conversion of folder's main into a fresh staging folder.
async fn convert(
    options: &ConvertOptions,
    folder: &Path,
    main: &str,
) -> (Conversion, tempfile::TempDir) {
    let source = tempfile::tempdir().unwrap();
    support::copy_dir(folder, source.path());
    let staging = tempfile::tempdir().unwrap();
    let run = if main.ends_with(".typ") {
        typst_to_latex(source.path(), main, staging.path(), options, &quiet).await
    } else {
        latex_to_typst(source.path(), main, staging.path(), options, &quiet).await
    };
    (run.expect("the conversion"), staging)
}

/// 2.8's expectNothingLost.
fn expect_nothing_lost(checks: &Checks, what: &str) {
    assert!(checks.compiles, "{what}: {:?}", checks.diagnostics);
    assert!(
        checks.labels.missing.is_empty(),
        "{what} labels: {:?}",
        checks.labels.missing
    );
    assert_eq!(
        checks.references.kept, checks.references.source,
        "{what} references: {:?}",
        checks.references.lost
    );
    assert_eq!(
        checks.citations.kept, checks.citations.source,
        "{what} citations: {:?}",
        checks.citations.lost
    );
    assert_eq!(
        checks.citations.invented.clone().unwrap_or_default(),
        Vec::<String>::new(),
        "{what} invented citations"
    );
    assert_eq!(
        checks.equations.output, checks.equations.source,
        "{what} numbered equations"
    );
    for (kind, f) in checks.floats_in_order() {
        assert_eq!(f.output, f.source, "{what} {kind}");
    }
    assert!(
        checks.words.coverage >= 0.95,
        "{what} words {}",
        checks.words.coverage
    );
    assert!(checks.ok, "{what}: {checks:?}");
}

/// The project in folder there and back again.
struct Trip {
    first: Conversion,
    second: Conversion,
    back: tempfile::TempDir,
    first_dir: tempfile::TempDir,
}

async fn round_trip(options: &ConvertOptions, folder: &Path, main: &str) -> Trip {
    let (first, first_dir) = convert(options, folder, main).await;
    let back = tempfile::tempdir().unwrap();
    let second = if main.ends_with(".typ") {
        latex_to_typst(
            first_dir.path(),
            &first.main_file,
            back.path(),
            options,
            &quiet,
        )
        .await
    } else {
        typst_to_latex(
            first_dir.path(),
            &first.main_file,
            back.path(),
            options,
            &quiet,
        )
        .await
    }
    .expect("the conversion back");
    Trip {
        first,
        second,
        back,
        first_dir,
    }
}

static INPUTS: LazyLock<Regex> = LazyLock::new(|| re(r"\\(?:input|include)\s*\{([^}]+)\}"));

/// A main file with its \input and \include files in place, comments gone.
fn inline(folder: &Path, rel: &str, depth: usize) -> String {
    let text = std::fs::read_to_string(folder.join(rel)).unwrap_or_default();
    let text = re(r"(?m)(^|[^\\])%[^\n]*")
        .replace_all(&text, "$1")
        .into_owned();
    if depth > 10 {
        return text;
    }
    INPUTS
        .replace_all(&text, |c: &regex::Captures<'_>| {
            let name = c[1].trim();
            let name = if name.ends_with(".tex") {
                name.to_owned()
            } else {
                format!("{name}.tex")
            };
            format!("\n{}\n", inline(folder, &name, depth + 1))
        })
        .into_owned()
}

fn list(text: &str, pattern: &str) -> Vec<String> {
    let mut out: Vec<String> = re(pattern)
        .captures_iter(text)
        .flat_map(|c| {
            c[1].split(',')
                .map(|x| x.trim().to_owned())
                .collect::<Vec<_>>()
        })
        .filter(|x| !x.is_empty())
        .collect();
    out.sort();
    out
}

/// What a LaTeX project says of itself (2.8's latexSummary).
fn latex_summary(folder: &Path) -> BTreeMap<&'static str, String> {
    let text = inline(folder, "main.tex", 0);
    let mut labels = list(&text, r"\\label\{([^}]*)\}");
    labels.extend(list(&text, r"\blabel=\{?([^,}\]\s]+)"));
    labels.sort();
    labels.dedup();
    let mut tables: Vec<String> = re(r"\\begin\{(tabular\*?|tabularx|xltabular|threeparttable)\}")
        .captures_iter(&text)
        .map(|c| c[1].to_owned())
        .collect();
    tables.sort();
    let mut pictures: Vec<String> =
        re(r"\\begin\{(?:tikzpicture|circuitikz)\}|\\includestandalone(?:\[[^\]]*\])?\{[^}]*\}")
            .find_iter(&text)
            .map(|m| m.as_str().to_owned())
            .collect();
    pictures.sort();
    BTreeMap::from([
        (
            "class",
            re(r"\\documentclass\s*(?:\[[^\]]*\])?\s*\{[^}]+\}")
                .find(&text)
                .map(|m| m.as_str().to_owned())
                .unwrap_or_default(),
        ),
        ("labels", labels.join(",")),
        (
            "references",
            list(
                &text,
                r"\\(?:[cC]ref|ref|eqref|autoref|pageref)\*?\{([^}]*)\}",
            )
            .join(","),
        ),
        (
            "citations",
            list(
                &text,
                r"\\(?:[A-Za-z]*cite[A-Za-z]*|nocite)\*?(?:\[[^\]]*\])*\{([^}]*)\}",
            )
            .join(","),
        ),
        ("tables", tables.join(",")),
        ("pictures", pictures.join(",")),
        (
            "titlePage",
            re(r"\\begin\{titlepage\}[\s\S]*?\\end\{titlepage\}")
                .find(&text)
                .map(|m| m.as_str().to_owned())
                .unwrap_or_default(),
        ),
        (
            "numbering",
            re(r"\\pagenumbering\{\w+\}|\\pagestyle\{\w+\}")
                .find_iter(&text)
                .map(|m| m.as_str())
                .collect::<Vec<_>>()
                .join(","),
        ),
    ])
}

/// The units a LaTeX project writes, \SI as \qty.
fn latex_units(folder: &Path) -> Vec<String> {
    let text = inline(folder, "main.tex", 0);
    let mut out: Vec<String> = re(r"\\(?:qty|SI)\{([^{}]*)\}\{([^{}]*)\}|\\(num|ang)\{([^{}]*)\}")
        .captures_iter(&text)
        .map(|c| match c.get(1) {
            Some(n) => format!("qty {} {}", n.as_str(), &c[2]),
            None => format!("{} {}", &c[3], &c[4]),
        })
        .collect();
    out.sort();
    out
}

/// Every item of source that items has, repeats counted: what is missing from it.
fn missing_from(source: &[String], items: &[String]) -> Vec<String> {
    let mut left = items.to_vec();
    source
        .iter()
        .filter(|x| match left.iter().position(|y| y == *x) {
            Some(at) => {
                left.remove(at);
                false
            }
            None => true,
        })
        .cloned()
        .collect()
}

fn expect_same(trip: &Trip, what: &str) {
    expect_nothing_lost(&trip.first.checks, &format!("{what} there"));
    expect_nothing_lost(&trip.second.checks, &format!("{what} back"));
    assert_eq!(
        trip.second.checks.equations.output, trip.first.checks.equations.source,
        "{what}: numbered equations"
    );
    let back = trip.second.checks.floats_in_order();
    for (i, (kind, f)) in trip.first.checks.floats_in_order().into_iter().enumerate() {
        assert_eq!(back[i].1.output, f.source, "{what}: {kind}");
    }
}

fn tools() -> Option<support::Tools> {
    match support::latex_tools() {
        Ok(t) => Some(t),
        Err(reason) => {
            support::skipped(&reason);
            None
        }
    }
}

fn latex_documents() -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = [
        "simple-document",
        "report-thesis",
        "maths-notes",
        "electronics-notes",
        "coding-report",
        "cv",
        "letter",
    ]
    .iter()
    .map(|n| ((*n).to_owned(), support::templates().join(n)))
    .collect();
    out.push((
        "stress document".into(),
        support::fixtures().join("stress-latex"),
    ));
    out
}

#[tokio::test(flavor = "multi_thread")]
async fn each_latex_document_goes_to_typst_and_back_as_it_was() {
    let Some(tools) = tools() else { return };
    for (name, folder) in latex_documents() {
        let trip = round_trip(&tools.options, &folder, "main.tex").await;
        expect_same(&trip, &name);
        let (before, after) = (latex_summary(&folder), latex_summary(trip.back.path()));
        assert_eq!(
            missing_from(&latex_units(&folder), &latex_units(trip.back.path())),
            Vec::<String>::new(),
            "{name}: units"
        );
        for (key, value) in before {
            assert_eq!(after[key], value, "{name}: {key}");
        }
    }
}
fn fancy(p: &str) -> fancy_regex::Regex {
    fancy_regex::Regex::new(p).unwrap()
}

fn fancy_all<'t>(p: &str, text: &'t str) -> Vec<fancy_regex::Captures<'t, str>> {
    fancy(p).captures_iter(text).map_while(Result::ok).collect()
}

/// A Typst main file with its `#include "/x.typ"` files in place, five deep.
fn expand(folder: &Path, rel: &str, depth: usize) -> String {
    let text = std::fs::read_to_string(folder.join(rel)).unwrap_or_default();
    if depth >= 5 {
        return text;
    }
    re(r#"(?m)^#include\s+"/?([^"]+)""#)
        .replace_all(&text, |c: &regex::Captures<'_>| {
            expand(folder, &c[1], depth + 1)
        })
        .into_owned()
}

/// Where the call starting at `#` at i ends: its (…) and any […] after it, brackets balanced.
fn call_end(text: &str, i: usize) -> usize {
    let b = text.as_bytes();
    let mut k = i + 1;
    while k < b.len() && (b[k].is_ascii_alphanumeric() || matches!(b[k], b'.' | b'-' | b'_')) {
        k += 1;
    }
    while k < b.len() && (b[k] == b'(' || b[k] == b'[') {
        let (open, close) = if b[k] == b'(' {
            (b'(', b')')
        } else {
            (b'[', b']')
        };
        let mut depth = 0;
        while k < b.len() {
            if b[k] == b'\\' {
                k += 2;
                continue;
            }
            if b[k] == open {
                depth += 1;
            } else if b[k] == close {
                depth -= 1;
                if depth == 0 {
                    k += 1;
                    break;
                }
            }
            k += 1;
        }
    }
    k
}

/// What a Typst project says of itself (2.8's typstSummary).
fn typst_summary(folder: &Path) -> BTreeMap<&'static str, String> {
    let text = expand(folder, "main.typ", 0);
    let text = re(r"```[\s\S]*?```|`[^`\n]*`")
        .replace_all(&text, "")
        .into_owned();
    let text = re(r"(?m)^[ \t]*//.*$").replace_all(&text, "").into_owned();
    let text = re(r#"(?m)^#import\s+"[^"\n]*""#)
        .replace_all(&text, "")
        .into_owned();
    let mut labels: Vec<String> = fancy_all(r"(?<![\w(<])<([A-Za-z0-9_:.-]+)>", &text)
        .iter()
        .map(|c| c[1].to_owned())
        .collect();
    labels.sort();
    labels.dedup();
    let ats: Vec<String> = fancy_all(
        r"(?<![\p{L}\p{N}\\/])@([A-Za-z0-9_:.-]*[A-Za-z0-9_-])",
        &text,
    )
    .iter()
    .map(|c| c[1].to_owned())
    .collect();
    let mut references: Vec<String> = ats.iter().filter(|a| labels.contains(a)).cloned().collect();
    references.extend(
        re(r"#ref\(<([^>]+)>")
            .captures_iter(&text)
            .map(|c| c[1].to_owned()),
    );
    references.sort();
    let mut citations: Vec<String> = ats
        .iter()
        .filter(|a| !labels.contains(a))
        .cloned()
        .collect();
    citations.extend(
        re(r"#cite\(<([^>]+)>")
            .captures_iter(&text)
            .map(|c| c[1].to_owned()),
    );
    citations.sort();
    let mut pictures: Vec<String> =
        re(r#"include\s+"/?(diagrams/[^"]+)"|image\("/?(diagrams/[^"]+)""#)
            .find_iter(&text)
            .map(|m| m.as_str().to_owned())
            .collect();
    pictures.sort();
    let titled = re(r"(?m)^#(?:align|page)\(")
        .find_iter(&text)
        .map(|m| &text[m.start()..call_end(&text, m.start())])
        .find(|c| c.contains("title()") || c.contains("#v(1fr)"))
        .map(|c| re(r"\s+").replace_all(c, " ").into_owned())
        .unwrap_or_default();
    let numbering: Vec<String> = re(r"#set page\(([^\n]*)\)")
        .captures_iter(&text)
        .filter_map(|c| {
            re(r#"numbering:\s*("[^"]*"|none)"#)
                .captures(&c[1])
                .map(|n| n[1].to_owned())
        })
        .collect();
    BTreeMap::from([
        ("labels", labels.join(",")),
        ("references", references.join(",")),
        ("citations", citations.join(",")),
        (
            "tables",
            fancy_all(r"(?<![\w.])table\(", &text).len().to_string(),
        ),
        ("pictures", pictures.join(",")),
        ("titlePage", titled),
        ("numbering", numbering.join(",")),
    ])
}

/// The typed units a Typst project writes.
fn typst_units(folder: &Path) -> Vec<String> {
    let text = expand(folder, "main.typ", 0);
    let mut out: Vec<String> = fancy_all(
        r#"(?<![\w.,])(\d[\d,]*(?:\.\d+)?)~([^\s,;:!?\])}"'<]*[^\s,;:!?\])}"'<.])"#,
        &text,
    )
    .iter()
    .map(|c| format!("{} {}", &c[1], &c[2]))
    .collect();
    out.sort();
    out
}

fn typst_documents() -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = [
        "typst-document",
        "typst-report",
        "typst-maths-notes",
        "typst-electronics-notes",
        "typst-coding-report",
        "typst-letter",
        "typst-cv",
    ]
    .iter()
    .map(|n| ((*n).to_owned(), support::templates().join(n)))
    .collect();
    out.push((
        "Typst stress document".into(),
        support::fixtures().join("stress-typst"),
    ));
    out
}

#[tokio::test(flavor = "multi_thread")]
async fn each_typst_document_goes_to_latex_and_back_as_it_was() {
    let Some(tools) = tools() else { return };
    for (name, folder) in typst_documents() {
        let trip = round_trip(&tools.options, &folder, "main.typ").await;
        expect_same(&trip, &name);
        let (before, after) = (typst_summary(&folder), typst_summary(trip.back.path()));
        assert_eq!(
            missing_from(&typst_units(&folder), &typst_units(trip.back.path())),
            Vec::<String>::new(),
            "{name}: units"
        );
        for (key, value) in before {
            assert_eq!(after[key], value, "{name}: {key}");
        }
    }
}

fn read(dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(rel)).unwrap_or_default()
}

fn has(pattern: &str, text: &str) -> bool {
    fancy(pattern).is_match(text).unwrap_or(false)
}

#[tokio::test(flavor = "multi_thread")]
async fn the_stress_document_comes_back_with_its_pictures_tikz_code_in_a_sentence_minipages_xltabular_and_comments()
 {
    let Some(tools) = tools() else { return };
    let trip = round_trip(
        &tools.options,
        &support::fixtures().join("stress-latex"),
        "main.tex",
    )
    .await;
    let latex = read(trip.back.path(), "main.tex");
    assert!(has(r"(?m)^\\usepackage\{standalone\}", &latex));
    assert!(
        has(
            r"\\begin\{figure\}\[ht\]\n  \\centering\n  \\begin\{tikzpicture\}\n    \\begin\{semilogxaxis\}",
            &latex
        ),
        "the plot's TikZ back in its figure"
    );
    assert!(
        latex.contains("% sampled in powers of ten so the points spread evenly along the log axis")
    );
    assert!(latex.contains("\\includestandalone[width=0.6\\linewidth]{diagrams/amp}"));
    assert!(
        !trip.back.path().join("diagrams/converted-1.pdf").exists()
            && trip.back.path().join("diagrams/amp.tex").exists(),
        "the PDFs made on the way are gone"
    );
    assert!(latex.contains("\\lstinline[language=Python]|heapq.heappop(queue)|,\nand a command is written \\verb|\\cref|."));
    assert!(has(
        r"\\begin\{minipage\}\[t\]\{0\.48\\linewidth\}[\s\S]*\\label\{fig:left\}\n {4}\\end\{minipage\}\\hfill",
        &latex
    ));
    assert!(has(
        r"\\begin\{xltabular\}\{\\linewidth\}\{lX\}\n {4}\\caption\{Readings, in a table that may break across pages\.\}\\label\{tab:long\} \\\\",
        &latex
    ));
    assert!(has(
        r"\\begin\{threeparttable\}[\s\S]*Score\\tnote\{a\}[\s\S]*\\item\[a\] Averaged over five runs\.",
        &latex
    ));
    assert!(latex.contains("\\cref{tab:long} may run across pages.\n% a comment inside a paragraph stays in it\nIts heading rows"));
    assert!(latex.contains("% A comment on a line of its own comes over as a comment."));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_report_comes_back_with_its_class_title_page_and_front_matter_numbered_i_ii_iii() {
    let Some(tools) = tools() else { return };
    let trip = round_trip(
        &tools.options,
        &support::templates().join("report-thesis"),
        "main.tex",
    )
    .await;
    let latex = read(trip.back.path(), "main.tex");
    assert!(latex.starts_with("\\documentclass[11pt,a4paper]{report}"));
    assert!(latex.contains("% The title page is numbered a, so its link target can’t clash with page 1 or page i\n\n\\pagenumbering{alph}\n\n\\begin{titlepage}"));
    assert!(latex.contains("\\end{titlepage}\n\n% Front matter is numbered i, ii, iii; chapter 1 starts again at 1\n\n\\pagenumbering{roman}"));
    assert!(
        latex.contains("\\listoffigures\n\n\\listoftables\n\n\\clearpage\n\\pagenumbering{arabic}")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_typst_report_comes_back_with_its_title_page_and_the_drawings_it_includes() {
    let Some(tools) = tools() else { return };
    let folder = support::templates().join("typst-report");
    let trip = round_trip(&tools.options, &folder, "main.typ").await;
    let latex = read(trip.first_dir.path(), "main.tex");
    assert!(has(
        r"\\pagenumbering\{alph\}\n\n\\begin\{titlepage\}[\s\S]*\\end\{titlepage\}\n\n\\pagenumbering\{roman\}",
        &latex
    ));
    let typst = read(trip.back.path(), "main.typ");
    let source = read(&folder, "main.typ");
    let start = source.find("#align(center)[").unwrap();
    let end = source.find("#set page(numbering: \"i\")").unwrap();
    assert!(
        typst.contains(source[start..end].trim()),
        "the title page as it was"
    );
    assert!(typst.contains("#figure(include \"/diagrams/monthly.typ\", caption: [Energy produced in each month of 2025.]) <fig:monthly>"));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_typst_stress_documents_drawings_come_back_as_the_figure_drew_them() {
    let Some(tools) = tools() else { return };
    let trip = round_trip(
        &tools.options,
        &support::fixtures().join("stress-typst"),
        "main.typ",
    )
    .await;
    let typst = read(trip.back.path(), "main.typ");
    assert!(typst.contains("#figure(include \"/diagrams/divider.typ\", caption: [A divider, drawn in plain Typst.]) <fig:divider>"));
    assert!(typst.contains("#figure(rect(width: 40mm, height: 15mm, stroke: 0.5pt, fill: luma(240)), caption: [A box drawn by the figure itself.]) <fig:box>"));
    assert!(typst.contains("code in\na sentence reads `heapq.heappop(queue)`"));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_typst_syntax_document_goes_typst_to_latex_to_typst_its_packages_figure_back_as_the_drawings_file()
 {
    let Some(tools) = tools() else { return };
    support::copy_dir(
        &support::fixtures().join("typst-packages"),
        &tools.packages(),
    );
    let folder = support::fixtures().join("typst-syntax");
    let trip = round_trip(&tools.options, &folder, "main.typ").await;
    let mut before = typst_summary(&folder);
    let mut after = typst_summary(trip.back.path());
    let (pictures, back) = (
        before.remove("pictures").unwrap(),
        after.remove("pictures").unwrap(),
    );
    let page = after.remove("titlePage").unwrap();
    before.remove("titlePage");
    expect_same(&trip, "typst-syntax");
    for (key, value) in before {
        assert_eq!(after[key], value, "typst-syntax: {key}");
    }
    assert!(
        page.contains("#title() Your Name \\ School of Engineering \\ 3 November 2026"),
        "{page}"
    );
    let typst = read(trip.back.path(), "main.typ");
    assert!(typst.contains("#figure(include \"/diagrams/converted-4.typ\", caption: [A drawing made with a package.]) <fig:sketch>"));
    assert_eq!((pictures.as_str(), back.split(',').count()), ("", 4));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_edited_since_it_was_converted_comes_back_with_its_edits_the_record_matched_where_it_still_can_be()
 {
    let Some(tools) = tools() else { return };
    // the Typst report: its title page reworded, so the record's no longer matches and the rules write it
    let (_, report) = convert(
        &tools.options,
        &support::templates().join("report-thesis"),
        "main.tex",
    )
    .await;
    let typst = read(report.path(), "main.typ");
    std::fs::write(
        report.path().join("main.typ"),
        typst.replace(
            "A thesis submitted in partial fulfilment",
            "A report submitted in partial fulfilment",
        ),
    )
    .unwrap();
    let back = tempfile::tempdir().unwrap();
    let edited = typst_to_latex(
        report.path(),
        "main.typ",
        back.path(),
        &tools.options,
        &quiet,
    )
    .await
    .unwrap();
    expect_nothing_lost(&edited.checks, "edited report");
    let latex = read(back.path(), "main.tex");
    assert!(latex.starts_with("\\documentclass[11pt,a4paper]{report}"));
    assert!(has(
        r"\\begin\{titlepage\}\n {2}\\centering\n {2}\\vspace\*\{30mm\}[\s\S]*A report submitted in partial fulfilment[\s\S]*\\end\{titlepage\}",
        &latex
    ));

    // the stress document: one picture's TikZ edited, another's deleted, and a record written oddly
    let (_, stressed) = convert(
        &tools.options,
        &support::fixtures().join("stress-latex"),
        "main.tex",
    )
    .await;
    let plot = stressed.path().join("diagrams/converted-1.tex");
    std::fs::write(
        &plot,
        read(stressed.path(), "diagrams/converted-1.tex").replace("samples=100", "samples=50"),
    )
    .unwrap();
    std::fs::remove_file(stressed.path().join("diagrams/converted-2.tex")).unwrap();
    let record_file = stressed.path().join(".spectrum/conversion.json");
    let mut record: serde_json::Value =
        serde_json::from_str(&read(stressed.path(), ".spectrum/conversion.json")).unwrap();
    record["regions"] = serde_json::json!([{ "kind": "titlepage", "file": "main.typ", "written": "not in the file", "source": "\\fail" }, { "file": "main.typ" }]);
    record["inlineCode"] = serde_json::json!([{ "text": 5 }]);
    std::fs::write(record_file, record.to_string()).unwrap();
    let stress_back = tempfile::tempdir().unwrap();
    let result = typst_to_latex(
        stressed.path(),
        "main.typ",
        stress_back.path(),
        &tools.options,
        &quiet,
    )
    .await
    .unwrap();
    expect_nothing_lost(&result.checks, "edited stress document");
    let latex = read(stress_back.path(), "main.tex");
    assert!(latex.contains("samples=50"), "the edited TikZ");
    assert!(
        has(
            r"\\includegraphics[^\n]*\{diagrams/converted-2\.pdf\}",
            &latex
        ),
        "a picture whose source is gone stays its PDF"
    );
    assert!(!latex.contains("\\fail"));
    assert!(
        latex.contains("\\lstinline|heapq.heappop(queue)|"),
        "code in a sentence by the rule, the record's unreadable"
    );
}

/// Every file under root with its bytes, to show a conversion leaves it as it was.
fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                out.insert(
                    path.strip_prefix(root).unwrap().to_path_buf(),
                    std::fs::read(&path).unwrap(),
                );
            }
        }
    }
    out
}

// 2.8's 'the route makes a new Typst project and leaves the LaTeX one as it was'
#[tokio::test(flavor = "multi_thread")]
async fn convert_project_makes_a_new_typst_project_and_leaves_the_latex_one_as_it_was() {
    let Some(tools) = tools() else { return };
    let paths = spectrum_core::AppPaths::new(
        tools.data.path().join("data"),
        tools.data.path().join("logs"),
        tools.data.path().join("projects"),
    );
    let fixture = support::fixtures().join("stress-latex");
    let (source, _) = spectrum_core::project::create_project(
        &paths.registry_file(),
        &paths.projects_dir,
        "Stress",
        |root| {
            support::copy_dir(&fixture, root);
            Ok(())
        },
    )
    .unwrap();
    let before = snapshot(&source);
    let refused = convert_project(
        &paths,
        &source,
        "references.bib",
        Target::Typst,
        &tools.options,
        &quiet,
    )
    .await;
    assert!(matches!(
        refused,
        Err(spectrum_convert::ConvertError::Refused(_))
    ));
    let made = convert_project(
        &paths,
        &source,
        "main.tex",
        Target::Typst,
        &tools.options,
        &quiet,
    )
    .await
    .unwrap();
    assert!(made.conversion.checks.ok);
    assert_eq!(made.meta.name, "Stress (Typst)");
    assert_eq!(made.meta.main_file.as_deref(), Some("main.typ"));
    assert!(made.root.join("main.typ").exists() && made.root.join("refs.bib").exists());
    assert_eq!(
        snapshot(&source),
        before,
        "the source project is never changed"
    );
    let back = convert_project(
        &paths,
        &made.root,
        "main.typ",
        Target::Latex,
        &tools.options,
        &quiet,
    )
    .await
    .unwrap();
    assert_eq!(back.meta.name, "Stress (Typst) (LaTeX)");
    assert!(back.conversion.checks.ok);
}
