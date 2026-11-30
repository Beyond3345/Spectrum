//! Typst to LaTeX, end to end: 2.8's `convert.test.js` cases for that direction, with pandoc, the
//! built-in Typst and a LaTeX engine with Biber. Each test is skipped when they aren't here.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "tests"
)]

#[path = "support.rs"]
mod support;

use std::path::Path;

use regex::Regex;
use spectrum_convert::{Checks, Conversion, typst_to_latex};
use support::Tools;
use tempfile::TempDir;
use tokio::sync::{Semaphore, SemaphorePermit};

/// Each conversion launches several real compilers, some with worker pools of their own.
/// Bound that fan-out even when libtest runs many tests alongside the workspace build.
async fn latex_tools() -> Result<(SemaphorePermit<'static>, Tools), String> {
    static COMPILER_SLOTS: Semaphore = Semaphore::const_new(2);
    let slot = COMPILER_SLOTS
        .acquire()
        .await
        .map_err(|err| err.to_string())?;
    Ok((slot, support::latex_tools()?))
}

/// A project converted into a fresh staging folder.
struct Converted {
    result: Conversion,
    staging: TempDir,
}

impl Converted {
    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.staging.path().join(rel)).unwrap()
    }

    fn has(&self, rel: &str) -> bool {
        self.staging.path().join(rel).is_file()
    }
}

/// The folder's main.typ converted, from a copy of the folder: a conversion only reads its
/// source, and the copy shows it.
async fn convert(folder: &Path, tools: &Tools) -> Converted {
    let source = tempfile::tempdir().unwrap();
    support::copy_dir(folder, source.path());
    let staging = tempfile::tempdir().unwrap();
    // the app runs a conversion on another thread
    let result = sendable(typst_to_latex(
        source.path(),
        "main.typ",
        staging.path(),
        &tools.options,
        &|_| {},
    ))
    .await
    .unwrap();
    Converted { result, staging }
}

fn sendable<T: Send>(future: T) -> T {
    future
}

/// A project of one main file in a fresh folder, converted.
async fn convert_text(source: &str, tools: &Tools) -> Converted {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.typ"), source).unwrap();
    convert(root.path(), tools).await
}

fn matches(text: &str, pattern: &str) -> bool {
    Regex::new(pattern).unwrap().is_match(text)
}

#[track_caller]
fn assert_match(text: &str, pattern: &str) {
    assert!(matches(text, pattern), "no match for {pattern} in:\n{text}");
}

#[track_caller]
fn expect_nothing_lost(checks: &Checks, what: &str) {
    assert!(checks.compiles, "{what}: {:?}", checks.diagnostics);
    assert!(checks.labels.missing.is_empty(), "{what} labels");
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
        checks.citations.invented.as_deref(),
        Some(&[][..]),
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
    assert!(checks.ok, "{what}");
}

fn counts(checks: &Checks) -> [Option<usize>; 4] {
    [
        Some(checks.labels.source),
        Some(checks.references.source),
        Some(checks.citations.source),
        checks.equations.source,
    ]
}

/// 'the <name> template converts to LaTeX and loses nothing'
async fn template_loses_nothing(name: &str) {
    let (_slot, tools) = match latex_tools().await {
        Ok(tools) => tools,
        Err(reason) => return support::skipped(&reason),
    };
    let converted = convert(&support::templates().join(name), &tools).await;
    let checks = &converted.result.checks;
    expect_nothing_lost(checks, name);
    assert_eq!(
        checks.undefined_references,
        Some(false),
        "{name} left a reference undefined"
    );
    assert_eq!(converted.result.main_file, "main.tex");
    let latex = converted.read("main.tex");
    assert_match(
        &latex,
        r"^\\documentclass\[\d+pt,a4paper\]\{(?:article|report)\}",
    );
    assert_match(&latex, r"\\usepackage\[australian\]\{babel\}");
    assert_match(&latex, r"\\usepackage\[capitalise,noabbrev\]\{cleveref\}");
    assert!(!matches(&latex, r"SPX[IBPH]\d+X"), "no token left");
    // the report's title page comes over as the LaTeX report's: sizes, space and the title itself
    if name == "typst-report" {
        assert_match(
            &latex,
            r"\\begin\{titlepage\}\n {2}\\centering\n {2}\\vspace\*\{30mm\}\n {2}\{\\LARGE\\bfseries Rooftop solar output across a Melbourne year\\par\}\n {2}\\vspace\{12mm\}\n {2}\{\\Large Your Name\\par\}[\s\S]*\\vfill[\s\S]*\\end\{titlepage\}",
        );
    }
}

macro_rules! template_tests {
    ($($test:ident => $name:literal),* $(,)?) => {
        $(
            #[tokio::test]
            async fn $test() {
                template_loses_nothing($name).await;
            }
        )*
    };
}

template_tests! {
    the_typst_document_template_converts_to_latex_and_loses_nothing => "typst-document",
    the_typst_report_template_converts_to_latex_and_loses_nothing => "typst-report",
    the_typst_maths_notes_template_converts_to_latex_and_loses_nothing => "typst-maths-notes",
    the_typst_electronics_notes_template_converts_to_latex_and_loses_nothing => "typst-electronics-notes",
    the_typst_coding_report_template_converts_to_latex_and_loses_nothing => "typst-coding-report",
    the_typst_letter_template_converts_to_latex_and_loses_nothing => "typst-letter",
    the_typst_cv_template_converts_to_latex_and_loses_nothing => "typst-cv",
}

// 'the Typst stress document converts to LaTeX with every label, reference, citation, equation
// and float'
#[tokio::test]
async fn the_typst_stress_document_converts_to_latex_with_every_label_reference_citation_equation_and_float()
 {
    let (_slot, tools) = match latex_tools().await {
        Ok(tools) => tools,
        Err(reason) => return support::skipped(&reason),
    };
    let converted = convert(&support::fixtures().join("stress-typst"), &tools).await;
    let checks = &converted.result.checks;
    expect_nothing_lost(checks, "stress-typst");
    assert_eq!(counts(checks), [Some(27), Some(26), Some(8), Some(2)]);
    let latex = converted.read("main.tex");
    for pattern in [
        r"a resistor of \\qty\{4\.7\}\{\\kilo\\ohm\}, a slew rate of \\qty\{13\}\{\\volt\\per\\micro\\second\}",
        r"(?s)\\qty\{1\.2 \\pm 0\.1\}\{\\metre\}.*\\qty\{47e3\}\{\\ohm\}",
        r"\\num\{7790\} hours of light at a\npitch of \\ang\{22\.5\}",
        r"\\parencite\[p\.~12\]\{Lamport1994\}",
        r"\\parencite\{Masters2013,Duffie2013\}",
        r"(?s)\\textcite\{Masters2013\}.*\\citeauthor\{Knuth1984\}.*\\citeyear\{Lamport1994\}",
        r"\\begin\{theorem\}\[Euclid\]\\label\{thm:euclid\}",
        r"\\begin\{subfigure\}",
        r"S\[table-format=4\.0\]",
        r"\\multirow\{2\}\{\*\}\{Season\} & \\multicolumn\{2\}\{c\}\{Energy \(kWh\)\}",
        r"\\cmidrule\(lr\)\{2-3\}",
        r"\\begin\{threeparttable\}[\s\S]*Score\\tnote\{a\}[\s\S]*\\item\[a\] Averaged over five runs\.",
        r"\\begin\{lstlisting\}\[language=Python, caption=\{Dijkstra's algorithm in Python\.\}, label=\{lst:python\}\]",
        r"\\While\{the queue \\\(Q\\\) is not empty\}[\s\S]*\\EndWhile",
        r"\\include\{chapters/results\}",
    ] {
        assert_match(&latex, pattern);
    }
    assert_match(
        &converted.read("chapters/results.tex"),
        r"\\section\{Results\}\\label\{sec:results\}",
    );
    // the Typst drawings become pictures with their source kept beside them
    assert!(converted.has("diagrams/divider.typ"));
    assert!(converted.has("diagrams/converted-2.typ"));
    assert!(converted.has("references.bib"));
}

// 'what only Typst's own parser reads converts too: a package's drawings, semicolons, a #text
// over lines, short rules and the document's own functions'
#[tokio::test]
async fn what_only_typsts_own_parser_reads_converts_too() {
    let (_slot, tools) = match latex_tools().await {
        Ok(tools) => tools,
        Err(reason) => return support::skipped(&reason),
    };
    // the stand-in drawing package, where Typst keeps the packages it has downloaded, so this
    // runs offline
    support::copy_dir(
        &support::fixtures().join("typst-packages"),
        &tools.packages(),
    );
    let converted = convert(&support::fixtures().join("typst-syntax"), &tools).await;
    let checks = &converted.result.checks;
    expect_nothing_lost(checks, "typst-syntax");
    assert_eq!(counts(checks), [Some(5), Some(5), Some(2), Some(1)]);
    let latex = converted.read("main.tex");
    for pattern in [
        // both rules of each line with two
        r"\\usepackage\[australian\]\{babel\}",
        r"\\section\{Statements on one line\}\\label\{sec:statements\}",
        // the #text over two lines is one line of the title block
        r"\\author\{Your Name\\\\\s*School of Engineering\}\n\\date\{3 November 2026\}",
        r"The op-amp's slew rate is \\qty\{13\}\{\\volt\\per\\micro\\second\}, as \\cref\{sec:pictures\} shows\. Spectrum reads a resistor rated at \\qty\{4\.7\}\{\\kilo\\ohm\}",
        r"which cites \\parencite\[p\.~45\]\{Masters2013\}",
        r"\\cmidrule\(lr\)\{2-3\}[\s\S]*\\cmidrule\(lr\)\{3-4\}[\s\S]*\\cmidrule\(lr\)\{1-2\}[\s\S]*\\cmidrule\(lr\)\{2-4\}",
        // a package's drawing in a line and on its own, a function with logic and the figure's,
        // each a picture from its source
        r"in a line, \\includegraphics\{diagrams/converted-\d\.pdf\}, or on its own:",
        r"\\begin\{center\}\n {2}\\includegraphics\{diagrams/converted-\d\.pdf\}\n\\end\{center\}",
    ] {
        assert_match(&latex, pattern);
    }
    for n in 1..=4 {
        assert!(
            converted.has(&format!("diagrams/converted-{n}.pdf")),
            "picture {n} compiled"
        );
        assert_match(
            &converted.read(&format!("diagrams/converted-{n}.typ")),
            r#"(?m)^#import "@preview/spectrum-sketch:0\.1\.0": sketch"#,
        );
    }
    let notes: Vec<&str> = converted
        .result
        .notes
        .iter()
        .map(|n| n.text.as_str())
        .collect();
    assert_match(
        &notes.join("\n"),
        "function boxed does more than Spectrum can write in LaTeX, so only the text given to it was kept",
    );
}

// '#move, #scale, #hide and #terms, which pandoc drops with their text, become LaTeX'
#[tokio::test]
async fn move_scale_hide_and_terms_which_pandoc_drops_with_their_text_become_latex() {
    let (_slot, tools) = match latex_tools().await {
        Ok(tools) => tools,
        Err(reason) => return support::skipped(&reason),
    };
    let source = [
        "The word #move(dy: -2pt)[lifted] sits higher, #move(dy: 1pt)[dropped] lower, #scale(150%)[Danger] is half as big again,",
        "#scale(x: 50%, reflow: true)[narrow] is squeezed and a #hide[secret] gap stays blank, while #move(dx: 3pt)[sideways] stays put.",
        "A #skew(ax: 10deg)[slanted], #overline[lined] and #repeat[dotted] word keep their text, as do #sub[low] and #super[high].",
        "",
        "#terms(",
        "  ([Logger], [A box that records the water level.]),",
        "  terms.item[Probe][A sensor pushed into the soil.],",
        ")",
        "",
    ]
    .join("\n");
    let converted = convert_text(&source, &tools).await;
    let checks = &converted.result.checks;
    expect_nothing_lost(checks, "move");
    assert!((checks.words.coverage - 1.0).abs() < f64::EPSILON);
    let latex = converted.read("main.tex");
    for pattern in [
        r"\\usepackage\{graphicx\}",
        r"The word \\raisebox\{2pt\}\{lifted\} sits higher, \\raisebox\{-1pt\}\{dropped\} lower, \\scalebox\{1\.5\}\{Danger\} is half as big again,\n\\scalebox\{0\.5\}\[1\]\{narrow\} is squeezed and a \\phantom\{secret\} gap stays blank, while sideways stays put\.",
        r"\\begin\{description\}\n {2}\\item\[Logger\] A box that records the water level\.\n {2}\\item\[Probe\] A sensor pushed into the soil\.\n\\end\{description\}",
        r"A slanted, lined and dotted word keep their text, as do \\textsubscript\{low\} and \\textsuperscript\{high\}\.",
    ] {
        assert_match(&latex, pattern);
    }
    let notes: Vec<&str> = converted
        .result
        .notes
        .iter()
        .map(|n| n.text.as_str())
        .collect();
    assert_match(
        &notes.join("\n"),
        r"LaTeX has no counterpart of this #move, so its text stays where it is\.[\s\S]*LaTeX has no counterpart of #overline, so only its text was kept\.",
    );
}

// 'Typst to LaTeX keeps a title page's alignment and a page of its own, and names the words it
// loses'
#[tokio::test]
async fn typst_to_latex_keeps_a_title_pages_alignment_and_a_page_of_its_own_and_names_the_words_it_loses()
 {
    let (_slot, tools) = match latex_tools().await {
        Ok(tools) => tools,
        Err(reason) => return support::skipped(&reason),
    };
    let source = [
        "#set document(title: [Field trip report])",
        "#set page(paper: \"a4\", margin: 25mm)",
        "#set text(size: 11pt, lang: \"en\", region: \"AU\")",
        "",
        "#page(numbering: none)[",
        "  #align(center + horizon)[",
        "    #text(size: 20pt, weight: \"bold\")[Bees on the Peninsula] \\",
        "    #v(8mm)",
        "    #grid(columns: (1fr, 1fr), align(left)[*Author* \\ Amelia Scott], align(right)[*Supervisor* \\ Dr Mei Lin])",
        "  ]",
        "]",
        "",
        "#align(right)[",
        "  #v(40mm)",
        "  #text(size: 24pt, weight: \"bold\", title())",
        "  #v(1fr)",
        "  Jack Wilson",
        "]",
        "",
        "= Hives",
        "",
        "We checked #underline[forty] hives and #move(dx: 1pt)[nudged] one.",
        "",
    ]
    .join("\n");
    let converted = convert_text(&source, &tools).await;
    let result = &converted.result;
    assert!(result.checks.ok, "{:?}", result.checks.diagnostics);
    let text = converted.read(&result.main_file);
    let notes = converted.read("conversion/notes.md");
    // a page of its own without title(), centred down the page, its grid's cells of two lines
    // each a tabular
    assert_match(
        &text,
        r"\\begin\{titlepage\}\n {2}\\centering\n {2}\\vspace\*\{\\fill\}\n {2}\{\\huge\\bfseries Bees on the Peninsula\\par\}[\s\S]*\\begin\{tabular\}\{@\{\}lr@\{\}\}\n {2}\\begin\{tabular\}\[t\]\{@\{\}l@\{\}\}\\textbf\{Author\}\\\\\nAmelia Scott\\end\{tabular\} & \\begin\{tabular\}\[t\]\{@\{\}r@\{\}\}\\textbf\{Supervisor\}\\\\\nDr Mei Lin\\end\{tabular\} \\\\[\s\S]*\\vspace\*\{\\fill\}\n\\end\{titlepage\}",
    );
    // right aligned
    assert_match(
        &text,
        r"\\begin\{titlepage\}\n {2}\\raggedleft\n {2}\\vspace\*\{40mm\}\n {2}\{\\Huge\\bfseries Field trip report\\par\}\n {2}\\vfill\n {2}Jack Wilson\\par\n\\end\{titlepage\}",
    );
    assert_match(&text, r"We checked \\ul\{forty\} hives");
    assert_match(&text, r"\\usepackage\{soul\}");
    // a sideways #move, which pandoc drops, keeps its text; a word lost after all is named
    assert_match(&text, r"hives and nudged one\.");
    assert_match(
        &notes,
        r"LaTeX has no counterpart of this #move, so its text stays where it is\.",
    );
    let edited = tempfile::tempdir().unwrap();
    support::copy_dir(converted.staging.path(), edited.path());
    std::fs::write(
        edited.path().join("main.tex"),
        text.replacen("and nudged one", "and one", 1),
    )
    .unwrap();
    let again = result.recheck(edited.path(), &tools.options).await;
    assert_eq!(again.words.lost, ["nudged"]);
}

/// The lines between a region's markers, as 2.8's `regionAt` read them.
fn region_at(text: &str, id: &str) -> Option<String> {
    let start = Regex::new(&format!(
        r"^\s*(?://|%) spectrum:region {id} start kind=[a-z-]+\s*$"
    ))
    .unwrap();
    let end = Regex::new(&format!(r"^\s*(?://|%) spectrum:region {id} end\s*$")).unwrap();
    let lines: Vec<&str> = text.split('\n').collect();
    let from = lines.iter().position(|l| start.is_match(l))?;
    let to = (from + 1..lines.len()).find(|&i| end.is_match(lines[i]))?;
    Some(lines[from + 1..to].join("\n"))
}

// 2.8's convert-tidy.test.js: 'from Typst too: a title page beyond the rule, a CV header, the
// document's own functions and a table in a grid'
#[tokio::test]
async fn from_typst_a_title_page_a_cv_header_own_functions_and_a_grid_table_are_marked() {
    let (_slot, tools) = match latex_tools().await {
        Ok(tools) => tools,
        Err(reason) => return support::skipped(&reason),
    };
    let converted = convert(&support::fixtures().join("regions-typst"), &tools).await;
    let result = &converted.result;
    assert!(result.checks.compiles, "{:?}", result.checks.diagnostics);
    let regions: Vec<(&str, &str)> = result
        .regions
        .iter()
        .map(|r| (r.id.as_str(), r.kind.as_str()))
        .collect();
    assert_eq!(
        regions,
        [
            ("r1", "titlepage"),
            ("r2", "cv-header"),
            ("r3", "unknown-environment"),
            ("r4", "unknown-command"),
            ("r5", "table-layout")
        ]
    );
    let latex = converted.read("main.tex");
    for r in &result.regions {
        assert!(
            region_at(&latex, &r.id).is_some(),
            "{} is marked with %",
            r.id
        );
    }
    assert!(result.regions[2].original.starts_with("#callout["));
    assert!(
        region_at(&latex, "r4")
            .unwrap()
            .starts_with("% TODO(spectrum): #kbd is a function of this document")
    );
    // the record in the project is the one returned, its keys 2.8's
    let record: serde_json::Value =
        serde_json::from_str(&converted.read(".spectrum/conversion.json")).unwrap();
    assert_eq!(record, result.record);
    assert_eq!(record["from"], "typst");
    assert_eq!(record["regions"].as_array().unwrap().len(), 5);
    let keys = converted.read(".spectrum/conversion.json");
    let order: Vec<usize> = [
        "\"version\"",
        "\"from\"",
        "\"to\"",
        "\"spectrum\"",
        "\"convertedAt\"",
        "\"source\"",
        "\"files\"",
        "\"pictures\"",
        "\"titlePages\"",
        "\"regions\"",
        "\"checks\"",
    ]
    .iter()
    .map(|key| keys.find(&format!("\n  {key}: ")).unwrap())
    .collect();
    assert!(order.is_sorted(), "the record's keys in 2.8's order");
}

// A project converted from LaTeX goes back with what its record keeps: the class and its options,
// the title page as it was, code in a sentence as it was written, and a picture's TikZ in its
// figure (2.8's round trips read the same record).
#[tokio::test]
async fn a_record_from_latex_puts_back_the_class_title_page_inline_code_and_tikz() {
    let (_slot, tools) = match latex_tools().await {
        Ok(tools) => tools,
        Err(reason) => return support::skipped(&reason),
    };
    let root = tempfile::tempdir().unwrap();
    let page = "#page(numbering: none)[#align(center)[#text(size: 20pt)[Back again]]]";
    let title_page = "\\begin{titlepage}\n  \\centering\n  {\\Huge Back again\\par}\n  \\vfill\n  \\textsc{As it was}\n\\end{titlepage}";
    let tikz = "\\begin{tikzpicture}\n  \\draw (0,0) -- (2,1);\n\\end{tikzpicture}";
    let write = |rel: &str, text: &str| {
        let path = root.path().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "main.typ",
        &[
            "#set document(title: [Back again])",
            "#set page(paper: \"a4\", margin: 25mm)",
            "#set text(size: 12pt, lang: \"en\", region: \"AU\")",
            "#set heading(numbering: \"1.1\")",
            "",
            page,
            "",
            "= Start <sec:start>",
            "",
            "Run `make all` first, as @fig:drawn shows.",
            "",
            "#figure(image(\"diagrams/drawn.pdf\", width: 50%), caption: [A drawing.]) <fig:drawn>",
            "",
        ]
        .join("\n"),
    );
    write(
        "diagrams/drawn.tex",
        &format!(
            "\\documentclass[tikz]{{standalone}}\n\\usepackage{{tikz}}\n\\begin{{document}}\n{tikz}\n\\end{{document}}\n"
        ),
    );
    write("diagrams/drawn.pdf", "%PDF-1.4\n");
    let record = serde_json::json!({
        "version": 1,
        "from": "latex",
        "to": "typst",
        "source": { "mainFile": "main.tex", "class": "article", "options": ["11pt", "a4paper", "twoside"] },
        "pictures": [{ "pdf": "diagrams/drawn.pdf", "source": "diagrams/drawn.tex", "kind": "tikz" }],
        "titlePages": [{ "kind": "titlepage", "file": "main.typ", "written": page, "source": title_page }],
        "inlineCode": [{ "text": "make all", "latex": "\\verb|make all|" }, { "text": "make all", "latex": "\\verb!make all!" }]
    });
    write(".spectrum/conversion.json", &record.to_string());
    let staging = tempfile::tempdir().unwrap();
    let result = typst_to_latex(
        root.path(),
        "main.typ",
        staging.path(),
        &tools.options,
        &|_| {},
    )
    .await
    .unwrap();
    let converted = Converted { result, staging };
    let latex = converted.read("main.tex");
    assert_match(
        &latex,
        r"^\\documentclass\[12pt,a4paper,twoside\]\{article\}",
    );
    assert!(latex.contains(title_page), "{latex}");
    assert!(latex.contains("Run \\verb|make all| first, as \\cref{fig:drawn} shows."));
    assert!(
        latex.contains(&format!(
            "\\begin{{figure}}[ht]\n  \\centering\n  {tikz}\n  \\caption{{A drawing.}}\n  \\label{{fig:drawn}}\n\\end{{figure}}"
        )),
        "{latex}"
    );
    assert_match(&latex, r"(?m)^\\usepackage\{tikz\} +% drawing diagrams$");
    // the TikZ is in its figure, so its PDF and the document it was compiled from go
    assert!(!converted.has("diagrams/drawn.pdf") && !converted.has("diagrams/drawn.tex"));
    assert!(
        converted.result.checks.compiles,
        "{:?}",
        converted.result.checks.diagnostics
    );
    // the record of this conversion pairs the title page the other way round, for the way back
    assert_eq!(
        converted.result.record["titlePages"][0],
        serde_json::json!({ "kind": "titlepage", "file": "main.tex", "written": title_page, "source": page })
    );
}
