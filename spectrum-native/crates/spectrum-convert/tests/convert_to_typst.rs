//! 2.8.1's `convert.test.js`, LaTeX to Typst: with pandoc and the built-in Typst, the house
//! templates and the stress document converted and checked as the conversion design's section 10
//! asks: each compiles and loses no label, reference, citation, numbered equation or float. Each
//! test passes with "skipped: <reason>" when the tools aren't here. Throwaway folders only.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers outside #[test] functions"
)]

#[path = "support.rs"]
mod support;

use std::path::Path;

use regex::Regex;
use spectrum_convert::{Checks, Conversion, ConvertError, latex_to_typst};
use tempfile::TempDir;

/// A conversion of a copy of folder's main file into a fresh staging folder.
async fn convert(
    folder: &Path,
    tools: &support::Tools,
) -> Result<(Conversion, TempDir), ConvertError> {
    let root = tempfile::tempdir().unwrap();
    support::copy_dir(folder, root.path());
    let staging = tempfile::tempdir().unwrap();
    let result = latex_to_typst(
        root.path(),
        "main.tex",
        staging.path(),
        &tools.options,
        &|_| {},
    )
    .await?;
    Ok((result, staging))
}

/// A project of one main file in a fresh folder, converted into another: the result, the staging
/// folder, the converted main file and the notes.
async fn convert_text(
    source: &[&str],
    tools: &support::Tools,
) -> (Conversion, TempDir, String, String) {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), source.join("\n")).unwrap();
    let (result, staging) = convert(root.path(), tools).await.unwrap();
    let text = read(staging.path(), &result.main_file);
    let notes = read(staging.path(), "conversion/notes.md");
    (result, staging, text, notes)
}

fn read(dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(rel)).unwrap()
}

fn matches(pattern: &str, text: &str) -> bool {
    Regex::new(pattern).unwrap().is_match(text)
}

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
        checks.citations.invented,
        Some(Vec::new()),
        "{what} invented citations"
    );
    assert_eq!(
        checks.equations.output, checks.equations.source,
        "{what} numbered equations"
    );
    for (kind, float) in checks.floats_in_order() {
        assert_eq!(float.output, float.source, "{what} {kind}");
    }
    assert!(
        checks.words.coverage >= 0.95,
        "{what} words {}",
        checks.words.coverage
    );
    assert!(checks.ok, "{what}");
}

async fn template_converts_and_loses_nothing(name: &str) {
    let tools = match support::tools() {
        Ok(tools) => tools,
        Err(reason) => return support::skipped(&reason),
    };
    let (result, staging) = convert(&support::templates().join(name), &tools)
        .await
        .unwrap();
    expect_nothing_lost(&result.checks, name);
    assert_eq!(result.main_file, "main.typ");
    let typst = read(staging.path(), "main.typ");
    assert!(typst.contains("#set page(paper: \"a4\""));
    assert!(typst.contains("lang: \"en\", region: \"AU\""));
    assert!(
        !matches(r"SPX[IBPRH]\d+X|@preview", &typst),
        "no token or package left"
    );
    assert!(staging.path().join("conversion/notes.md").is_file());
    let record: serde_json::Value =
        serde_json::from_str(&read(staging.path(), ".spectrum/conversion.json")).unwrap();
    assert_eq!(
        (
            record["from"].as_str(),
            record["to"].as_str(),
            record["source"]["mainFile"].as_str()
        ),
        (Some("latex"), Some("typst"), Some("main.tex"))
    );
    assert_eq!(record, result.record);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_simple_document_template_converts_to_typst_and_loses_nothing() {
    template_converts_and_loses_nothing("simple-document").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_report_thesis_template_converts_to_typst_and_loses_nothing() {
    template_converts_and_loses_nothing("report-thesis").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_maths_notes_template_converts_to_typst_and_loses_nothing() {
    template_converts_and_loses_nothing("maths-notes").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_electronics_notes_template_converts_to_typst_and_loses_nothing() {
    template_converts_and_loses_nothing("electronics-notes").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_coding_report_template_converts_to_typst_and_loses_nothing() {
    template_converts_and_loses_nothing("coding-report").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_cv_template_converts_to_typst_and_loses_nothing() {
    template_converts_and_loses_nothing("cv").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_letter_template_converts_to_typst_and_loses_nothing() {
    template_converts_and_loses_nothing("letter").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_beamer_slides_are_refused_as_there_is_no_typst_slides_template() {
    let tools = match support::tools() {
        Ok(tools) => tools,
        Err(reason) => return support::skipped(&reason),
    };
    let refused = convert(&support::templates().join("slides"), &tools).await;
    let error = refused.expect_err("the slides are refused");
    assert!(error.to_string().contains("Beamer presentation"), "{error}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_stress_document_converts_with_every_label_reference_citation_equation_and_float() {
    let tools = match support::tools() {
        Ok(tools) => tools,
        Err(reason) => return support::skipped(&reason),
    };
    let (result, staging) = convert(&support::fixtures().join("stress-latex"), &tools)
        .await
        .unwrap();
    let checks = &result.checks;
    expect_nothing_lost(checks, "stress");
    assert_eq!(
        (
            checks.labels.source,
            checks.references.source,
            checks.citations.source,
            checks.equations.source
        ),
        (32, 31, 9, Some(4))
    );
    let floats: Vec<(&str, Option<usize>)> = checks
        .floats_in_order()
        .into_iter()
        .map(|(kind, float)| (kind, float.source))
        .collect();
    assert_eq!(
        floats,
        [
            ("figure", Some(7)),
            ("subfigure", Some(2)),
            ("table", Some(5)),
            ("listing", Some(2)),
            ("algorithm", Some(1)),
            ("theorem", Some(6))
        ]
    );
    assert!(
        checks.words.lowest_section.is_some_and(|s| s >= 0.95),
        "each section keeps its words"
    );
    // one file out for each file in: the \input and the \include, with the definitions they share
    // in style.typ
    let units = read(staging.path(), "sections/units.typ");
    assert!(units.starts_with("#import \"/style.typ\": *"));
    assert!(units.contains("a resistor of 4.7~kΩ, a slew rate of\n13~V/µs"));
    assert!(units.contains("$f_c approx 1.03 thin \"kHz\"$"));
    let main = read(staging.path(), "main.typ");
    assert!(main.contains("#include \"/sections/units.typ\""));
    assert!(main.contains("#include \"/chapters/results.typ\""));
    assert!(
        main.contains("@sec:maths and @sec:floats hold"),
        "two labels in one \\cref"
    );
    assert!(
        main.contains("@Lamport1994[p.~12]"),
        "a citation keeps its page"
    );
    assert!(
        main.contains("$ x_1 (t) &= e^(3 t) + e^(-t) , $ <eq:first>"),
        "each numbered line of an align is an equation"
    );
    assert!(main.contains(
        "#theorem(title: [Euclid])[There are infinitely many prime numbers.] <thm:euclid>"
    ));
    assert!(main.contains(
        "[#subfigure(image(\"/figures/measured.png\", width: 100%), caption: [Measured output.]) <fig:measured>]"
    ));
    assert!(main.contains("kind: \"algorithm\", supplement: [Algorithm]"));
    assert!(main.contains("#smallcaps[ExtractMin];"));
    // pictures are compiled to PDF, or shown as a box saying they weren't, with their source kept
    // beside them
    for n in [1, 2] {
        assert!(
            staging
                .path()
                .join(format!("diagrams/converted-{n}.tex"))
                .is_file()
        );
    }
    assert!(
        main.contains("image(\"/diagrams/converted-1.pdf\")")
            || main.contains("Picture not converted")
    );
    assert!(
        read(staging.path(), "conversion/notes.md")
            .contains("An align with 2 numbered lines became 2 equations")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn latex_to_typst_keeps_the_text_of_boxes_letter_spacing_chemistry_sizes_spaces_own_lists_and_columns()
 {
    let tools = match support::tools() {
        Ok(tools) => tools,
        Err(reason) => return support::skipped(&reason),
    };
    let (result, staging, text, notes) = convert_text(
        &[
            "\\documentclass[11pt]{article}",
            "\\usepackage{multicol}",
            "\\newenvironment{checklist}{\\begin{list}{$\\square$}{}}{\\end{list}}",
            "\\newcounter{step}",
            "\\newenvironment{steps}{\\begin{list}{\\arabic{step}.}{\\usecounter{step}}}{\\end{list}}",
            "\\begin{document}",
            "",
            "\\noindent\\begin{minipage}[t]{0.6\\linewidth}",
            "{\\Large\\bfseries Ada Lovelace}\\\\",
            "\\small Analyst",
            "\\end{minipage}\\hfill",
            "\\begin{minipage}[t]{0.38\\linewidth}",
            "\\raggedleft \\faPhone\\ 0400 111 222",
            "\\end{minipage}",
            "",
            "Press the \\fbox{Reset} button; the box reads \\so{FRAGILE}; the water holds \\ce{NO3-} and \\ce{2H2 + O2 -> 2H2O}; the arrow points \\raisebox{1pt}{upwards} and {\\small (about 9000 rows)} fit.",
            "Gap\\quad one\\qquad two \\textbar{} three. The logger failed on 12 June\\marginpar{replaced under warranty} and went back.",
            "\\cvitem{Languages}{English and French}\\sethlcolor{yellow}",
            "",
            "\\begin{checklist}",
            "\\item Charge the logger",
            "\\end{checklist}",
            "",
            "\\begin{steps}",
            "\\item Dig a hole.",
            "\\end{steps}",
            "",
            "\\begin{multicols}{2}",
            "Twelve farms across the Wimmera.",
            "\\end{multicols}",
            "\\end{document}",
            "",
        ],
        &tools,
    )
    .await;
    assert!(result.checks.ok, "{:?}", result.checks.diagnostics);
    assert!(
        matches(
            r#"#text\(size: 14pt, weight: "bold"\)\[Ada Lovelace\] \\ #text\(size: 10pt\)\[Analyst\s*\]"#,
            &text
        ),
        "a size in a group, and one to the end of its minipage: {text}"
    );
    assert!(text.contains(
        "Press the #box(stroke: 0.4pt, inset: (x: 3pt), outset: (y: 3pt))[Reset] button; the box reads #text(tracking: 0.25em)[FRAGILE]"
    ));
    assert!(text.contains(
        "holds NO#sub[3]#super[−] and 2H#sub[2] + O#sub[2] → 2H#sub[2]O; the arrow points upwards and #text(size: 10pt)[(about 9000 rows)] fit."
    ));
    assert!(
        text.contains(
            "Gap #h(1em) one #h(2em) two | three. The logger failed on 12 June replaced under warranty and went back.\nLanguages English and French\n"
        ),
        "an unknown command’s text, apart from the word before it, and a setting’s none"
    );
    assert!(
        matches(r"(?m)^- Charge the logger$", &text),
        "the list the document defines, without its marker as a paragraph"
    );
    assert!(
        matches(r"(?m)^\+ Dig a hole\.$", &text),
        "and numbered when its label counts"
    );
    assert!(!matches(r"(?m)\$square\$|^\.$", &text));
    assert!(
        text.contains("#columns(2)[\nTwelve farms across the Wimmera.\n]"),
        "multicols, without its 2 as text"
    );
    // the minipages side by side are a CV header, though a command in them is unknown
    let kinds: Vec<&str> = result.regions.iter().map(|r| r.kind.as_str()).collect();
    assert_eq!(
        kinds,
        [
            "cv-header",
            "unknown-command",
            "unknown-environment",
            "unknown-environment"
        ]
    );
    assert_eq!(
        result.record["regions"],
        serde_json::to_value(&result.regions).unwrap()
    );
    assert!(result.regions[0].original.starts_with("\\begin{minipage}"));
    assert!(
        notes.contains("\\raisebox is not a command Spectrum knows, so only its text was kept.")
    );
    assert_eq!(result.checks.words.lost, Vec::<String>::new());
    assert!(
        notes.contains(
            "| Words | 100 per cent of the words, at least 100 per cent in each section |"
        )
    );
    // the safety net: the original's words count, a command's one-word text too, so any lost
    // would be named
    let edited = tempfile::tempdir().unwrap();
    support::copy_dir(staging.path(), edited.path());
    let changed = text
        .replacen("[Reset]", "[]", 1)
        .replacen("[FRAGILE]", "[]", 1)
        .replacen("NO#sub[3]", "#sub[3]", 1)
        .replacen("Languages English", "English", 1);
    std::fs::write(edited.path().join("main.typ"), changed).unwrap();
    let again = result.recheck(edited.path(), &tools.options).await;
    assert_eq!(again.words.lost, ["reset", "fragile", "no", "languages"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn xcolors_textcolor_colorbox_and_fcolorbox_become_typst_colours_and_no_colour_length_or_option_is_kept_as_text()
 {
    let tools = match support::tools() {
        Ok(tools) => tools,
        Err(reason) => return support::skipped(&reason),
    };
    let (result, _staging, text, notes) = convert_text(
        &[
            "\\documentclass{article}",
            "\\usepackage{xcolor}",
            "\\definecolor{brand}{HTML}{3366CC}",
            "\\begin{document}",
            "Pay \\fcolorbox{red}{white}{now} and \\colorbox{yellow!30}{today}, as \\textcolor{blue}{the notice} says.",
            "A \\textcolor[rgb]{0.2,0.4,0.6}{custom shade}, \\textcolor{brand}{our blue}, \\textcolor{gray!50!black}{dark grey} and \\textcolor{mystery}{odd words}.",
            "The \\foo{orange}{bright words}, \\qux{red!20}{mixed words}, \\quux{blue}{2pt}{tinted words}, \\resizebox{2cm}{!}{Outlet} and \\cvitem{Colour}{red}.",
            "\\end{document}",
            "",
        ],
        &tools,
    )
    .await;
    assert!(result.checks.ok, "{:?}", result.checks.diagnostics);
    assert_eq!(result.checks.words.lost, Vec::<String>::new());
    assert!(
        text.contains(
            "Pay #box(stroke: 0.4pt + rgb(\"#ff0000\"), fill: white, inset: (x: 3pt), outset: (y: 3pt))[now] and #box(fill: rgb(\"#ffff00\").lighten(70%), inset: (x: 3pt), outset: (y: 3pt))[today], as #text(fill: rgb(\"#0000ff\"))[the notice] says."
        ),
        "{text}"
    );
    assert!(text.contains(
        "A #text(fill: rgb(20%, 40%, 60%))[custom shade], #text(fill: rgb(\"#3366cc\"))[our blue], #text(fill: rgb(\"#808080\").darken(50%))[dark grey] and odd words."
    ));
    // an unknown command’s colour, colour mix, length and option are no text; a colour that is
    // the text stays
    assert!(text.contains("The bright words, mixed words, tinted words, Outlet and Colour red."));
    assert!(notes.contains("A colour Spectrum cannot write in Typst was left out of \\textcolor."));
}
