//! What a conversion must keep, both ways: regressions the 3.1 audit found (its ids are beside
//! each test). With pandoc, the built-in Typst and a LaTeX engine; skipped when they aren't here.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "tests"
)]

#[path = "support.rs"]
mod support;

use spectrum_compile::LatexEngine;
use spectrum_convert::{Conversion, ConvertError, latex_to_typst, typst_to_latex};
use std::path::Path;
use support::Tools;
use tempfile::TempDir;
use tokio::sync::Semaphore;

/// Each conversion launches several real compilers.
static SLOTS: Semaphore = Semaphore::const_new(3);

struct Converted {
    result: Conversion,
    text: String,
    notes: String,
    staging: TempDir,
}

/// One small picture, so the documents compile.
fn pictures(root: &Path) {
    const PNG: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, 0x49, 0x48, 0x44, 0x52, 0,
        0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1f, 0x15, 0xc4, 0x89, 0, 0, 0, 0x0d, 0x49, 0x44,
        0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0, 0x1f, 0, 5, 0, 1, 0xff, 0x89, 0x99,
        0x3d, 0x1d, 0, 0, 0, 0, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];
    for name in ["a.png", "b.png", "50% duty.png", "a#2.png"] {
        std::fs::write(root.join(name), PNG).unwrap();
    }
    std::fs::write(
        root.join("refs.bib"),
        "@book{smith,author={Smith, Ann},title={One},year={2020},publisher={P}}\n\
         @book{jones,author={Jones, Bob},title={Two},year={2021},publisher={P}}\n",
    )
    .unwrap();
}

async fn converted(main: &str, source: &str, tools: &Tools) -> Result<Converted, ConvertError> {
    let root = tempfile::tempdir().unwrap();
    pictures(root.path());
    std::fs::write(root.path().join(main), source).unwrap();
    converted_at(root.path(), main, tools).await
}

async fn converted_at(root: &Path, main: &str, tools: &Tools) -> Result<Converted, ConvertError> {
    let staging = tempfile::tempdir().unwrap();
    let (from, to, options) = (root, staging.path(), &tools.options);
    let result = if Path::new(main).extension().is_some_and(|e| e == "tex") {
        latex_to_typst(from, main, to, options, &|_| {}).await?
    } else {
        typst_to_latex(from, main, to, options, &|_| {}).await?
    };
    let read = |rel: &str| std::fs::read_to_string(staging.path().join(rel)).unwrap();
    Ok(Converted {
        text: read(&result.main_file),
        notes: read("conversion/notes.md"),
        result,
        staging,
    })
}

/// A LaTeX document with this body, converted to Typst.
async fn to_typst(packages: &str, body: &str) -> Option<Result<Converted, ConvertError>> {
    let _slot = SLOTS.acquire().await.unwrap();
    let tools = match support::tools() {
        Ok(tools) => tools,
        Err(reason) => {
            support::skipped(&reason);
            return None;
        }
    };
    let source = format!(
        "\\documentclass{{article}}\n{packages}\n\\begin{{document}}\n\\section{{Start}}\n{body}\n\\end{{document}}\n"
    );
    Some(converted("main.tex", &source, &tools).await)
}

/// A Typst document converted to LaTeX.
async fn to_latex(source: &str) -> Option<Result<Converted, ConvertError>> {
    to_latex_by(LatexEngine::Auto, source).await
}

/// A Typst document converted to LaTeX, compiled by this engine.
async fn to_latex_by(engine: LatexEngine, source: &str) -> Option<Result<Converted, ConvertError>> {
    let _slot = SLOTS.acquire().await.unwrap();
    let mut tools = match support::latex_tools() {
        Ok(tools) => tools,
        Err(reason) => {
            support::skipped(&reason);
            return None;
        }
    };
    tools.options.engine = engine;
    Some(converted("main.typ", source, &tools).await)
}

/// The conversion, or an early return where the tools aren't here.
macro_rules! converted {
    ($made:expr) => {
        match $made.await {
            Some(made) => match made {
                Ok(made) => made,
                Err(error) => panic!("nothing was converted: {error}"),
            },
            None => return,
        }
    };
}

// ─── LaTeX to Typst ───

/// convert-01
#[tokio::test(flavor = "multi_thread")]
async fn a_figure_keeps_both_its_pictures() {
    let made = converted!(to_typst(
        "\\usepackage{graphicx}",
        "\\begin{figure}[ht]\n\\includegraphics[width=0.4\\textwidth]{a.png}\n\\includegraphics[width=0.4\\textwidth]{b.png}\n\\caption{Both}\\label{fig:both}\n\\end{figure}\nSee Figure~\\ref{fig:both}.",
    ));
    assert!(
        made.text.contains("a.png") && made.text.contains("b.png"),
        "ok={}, but a picture is gone:\n{}",
        made.result.checks.ok,
        made.text
    );
}

/// convert-02
#[tokio::test(flavor = "multi_thread")]
async fn pseudocode_in_the_algorithmic_packages_capitals_is_kept() {
    let made = converted!(to_typst(
        "\\usepackage{algorithm,algorithmic}",
        "\\begin{algorithm}\n\\caption{Old}\n\\begin{algorithmic}\n\\STATE wombat\n\\IF{$x > 0$}\n\\STATE quokka\n\\ENDIF\n\\end{algorithmic}\n\\end{algorithm}",
    ));
    assert!(
        made.text.contains("wombat") && made.text.contains("quokka"),
        "ok={}, words {:?}:\n{}",
        made.result.checks.ok,
        made.result.checks.words,
        made.text
    );
}

/// convert-02
#[tokio::test(flavor = "multi_thread")]
async fn pseudocode_of_algorithm2e_is_kept_or_noted() {
    let made = converted!(to_typst(
        "\\usepackage{algorithm2e}",
        "\\begin{algorithm}\n\\KwIn{Some wombat}\n\\While{not done}{feed the quokka\\;}\n\\caption{Reading}\n\\end{algorithm}",
    ));
    assert!(
        made.text.contains("quokka"),
        "gone from the text; the notes:\n{1}\n{0}",
        made.text,
        made.notes
    );
}

/// convert-03
#[tokio::test(flavor = "multi_thread")]
async fn an_address_with_a_percent_sign_converts() {
    let made = converted!(to_typst(
        "\\usepackage{hyperref}",
        "See \\url{https://a.com/x%20y} for more text.\n\nSecond paragraph.",
    ));
    assert!(made.text.contains("https://a.com/x%20y"), "{}", made.text);
}

/// convert-04
#[tokio::test(flavor = "multi_thread")]
async fn code_in_minted_keeps_its_percent_signs() {
    let made = converted!(to_typst(
        "\\usepackage{minted}",
        "\\begin{minted}{python}\nx = 5 % 3\nprint(\"%d items\" % n)\n\\end{minted}",
    ));
    assert!(
        made.text.contains("x = 5 % 3") && made.text.contains("print(\"%d items\" % n)"),
        "{}",
        made.text
    );
}

/// convert-05
#[tokio::test(flavor = "multi_thread")]
async fn chinese_straight_after_a_citation_is_not_part_of_its_key() {
    let made = converted!(to_typst(
        "\\usepackage[backend=biber]{biblatex}\n\\addbibresource{refs.bib}",
        "如\\cite{smith}所示。\n\\printbibliography",
    ));
    assert!(
        made.result.checks.compiles && !made.text.contains("@smith所示"),
        "{:?}\n{}",
        made.result.checks.diagnostics,
        made.text
    );
}

/// convert-06
#[tokio::test(flavor = "multi_thread")]
async fn two_chinese_labels_stay_two_labels() {
    let made = converted!(to_typst(
        "",
        "\\section{引言}\\label{sec:引言}\n見第 \\ref{sec:方法} 節。\n\\section{方法}\\label{sec:方法}\n說明。",
    ));
    let labels: std::collections::BTreeSet<&str> = made
        .text
        .split('<')
        .skip(1)
        .filter_map(|t| t.split_once('>'))
        .map(|(label, _)| label)
        .filter(|label| label.starts_with("sec"))
        .collect();
    assert_eq!(labels.len(), 2, "{labels:?} in\n{}", made.text);
}

/// convert-07 and convert-08
const TABLE_WITH_A_SOURCE: &str = "\\begin{table}\\centering\n\\begin{tabular}{ll}a & b\\\\\\end{tabular}\n\\caption{T}\nSource: Bureau of Statistics\n\\end{table}";

/// convert-07: `ok` is what the sheet's "everything came through" goes by.
#[tokio::test(flavor = "multi_thread")]
async fn a_conversion_that_lost_words_is_not_ok() {
    let made = converted!(to_typst("", TABLE_WITH_A_SOURCE));
    let checks = &made.result.checks;
    assert!(
        checks.words.lost.is_empty() || !checks.ok,
        "ok, with {:?}",
        checks.words
    );
}

/// convert-08
#[tokio::test(flavor = "multi_thread")]
async fn a_source_line_under_a_table_is_kept() {
    let made = converted!(to_typst("", TABLE_WITH_A_SOURCE));
    assert!(made.text.contains("Bureau of Statistics"), "{}", made.text);
}

/// convert-08
#[tokio::test(flavor = "multi_thread")]
async fn a_source_line_under_a_picture_is_kept() {
    let made = converted!(to_typst(
        "\\usepackage{graphicx}",
        "\\begin{figure}\\centering\n\\includegraphics{a.png}\n\\caption{T}\nSource: Bureau of Statistics\n\\end{figure}",
    ));
    assert!(made.text.contains("Bureau of Statistics"), "{}", made.text);
}

/// convert-09
#[tokio::test(flavor = "multi_thread")]
async fn subfloats_keep_their_captions_and_pictures() {
    let made = converted!(to_typst(
        "\\usepackage{graphicx,subfig}",
        "\\begin{figure}\n\\subfloat[Left words]{\\includegraphics{a.png}\\label{fig:l}}\n\\subfloat[Right words]{\\includegraphics{b.png}}\n\\caption{Pair}\n\\end{figure}",
    ));
    for part in ["Left words", "Right words", "a.png", "b.png"] {
        assert!(made.text.contains(part), "{part} is gone:\n{}", made.text);
    }
}

/// convert-b-16
#[tokio::test(flavor = "multi_thread")]
async fn everyday_maths_commands_do_not_stop_typst() {
    for maths in [
        "\\bm{x}",
        "\\boxed{E=mc^2}",
        "\\lvert x \\rvert",
        "\\text{say \"hi\"}",
    ] {
        let made = converted!(to_typst(
            "\\usepackage{amsmath,bm}",
            &format!("Here ${maths}$.")
        ));
        assert!(
            made.result.checks.compiles,
            "{maths}: {:?}",
            made.result.checks.diagnostics
        );
    }
}

/// convert-b-17
#[tokio::test(flavor = "multi_thread")]
async fn limits_is_not_printed_as_a_word() {
    let made = converted!(to_typst("", "Here $\\prod\\limits_{i=1}^n a_i$."));
    assert!(
        !made.text.contains("product limits_") && !made.text.contains(" limits "),
        "{}",
        made.text
    );
}

/// convert-b-18
#[tokio::test(flavor = "multi_thread")]
async fn a_power_on_a_fraction_stays_on_the_whole_of_it() {
    let made = converted!(to_typst("", "Here $\\frac{a}{b}^2$."));
    assert!(!made.text.contains("a/b^2"), "{}", made.text);
}

/// convert-b-22
#[tokio::test(flavor = "multi_thread")]
async fn circled_operators_and_aleph_compile() {
    for maths in ["a \\otimes b", "a \\odot b", "a \\ominus b", "\\aleph"] {
        let made = converted!(to_typst(
            "\\usepackage{amssymb}",
            &format!("Here ${maths}$.")
        ));
        assert!(
            made.result.checks.compiles,
            "{maths}: {:?}",
            made.result.checks.diagnostics
        );
    }
}

/// convert-b-22: every command the maths tables have a symbol for, with the Typst the app runs.
#[tokio::test(flavor = "multi_thread")]
async fn every_maths_symbol_compiles_and_none_is_deprecated() {
    let tables = [
        include_str!("../src/maths/symbols_a.rs"),
        include_str!("../src/maths/symbols_b.rs"),
        include_str!("../src/maths/house.rs"),
    ]
    .concat();
    let names: Vec<&str> = tables
        .lines()
        .filter_map(|l| l.strip_prefix("    (\"")?.split_once("\", \""))
        .map(|(name, _)| name)
        .filter(|n| n.chars().all(|c| c.is_ascii_alphabetic()))
        // \hspace takes a length, and \middle a \left
        .filter(|n| !["hspace", "middle"].contains(n))
        .collect();
    assert!(names.len() > 900, "{}", names.len());
    let body: Vec<String> = names.iter().map(|n| format!("$\\{n}{{x}}$")).collect();
    let made = converted!(to_typst("\\usepackage{amsmath}", &body.join("\n")));
    let checks = &made.result.checks;
    assert!(
        checks.compiles && checks.diagnostics.is_empty(),
        "{:?}",
        checks.diagnostics
    );
    assert!(
        !made.notes.contains("Spectrum has no Typst"),
        "{}",
        made.notes
    );
}

/// convert-b-16: a command nothing knows costs one word and a note, not the document.
#[tokio::test(flavor = "multi_thread")]
async fn an_unknown_maths_command_is_noted_and_the_rest_compiles() {
    let made = converted!(to_typst(
        "",
        "Here $a \\wombat b$ and ${\\color{nocolour} c}$."
    ));
    assert!(
        made.result.checks.compiles && made.notes.contains("\\wombat"),
        "{:?}\n{}",
        made.result.checks.diagnostics,
        made.notes
    );
    assert!(made.notes.contains("nocolour"), "{}", made.notes);
}

// ─── Typst to LaTeX ───

/// convert-b-02
#[tokio::test(flavor = "multi_thread")]
async fn a_chapter_of_chinese_lost_is_seen_by_the_word_check() {
    let _slot = SLOTS.acquire().await.unwrap();
    let tools = match support::tools() {
        Ok(tools) => tools,
        Err(reason) => return support::skipped(&reason),
    };
    let body = "\\documentclass{article}\n\\begin{document}\n\\section{引言}\n這是第一章的內容。\n\\section{方法}\n這是第二章的內容。\n\\end{document}\n";
    let made = converted("main.tex", body, &tools).await.unwrap();
    let edited = tempfile::tempdir().unwrap();
    support::copy_dir(made.staging.path(), edited.path());
    let (kept, _) = made.text.split_once("方法").unwrap();
    std::fs::write(edited.path().join("main.typ"), kept).unwrap();
    let words = made
        .result
        .recheck(edited.path(), &tools.options)
        .await
        .words;
    assert!(
        words.coverage < 0.95,
        "a chapter is gone, and the check says {words:?}"
    );
}

/// convert-b-03
#[tokio::test(flavor = "multi_thread")]
async fn a_chinese_typst_document_becomes_latex_that_can_write_chinese() {
    let made = converted!(to_latex(
        "#set text(lang: \"zh\")\n= 引言\n这是中文正文。\n"
    ));
    assert!(
        made.result.checks.compiles,
        "{:?}",
        made.result.checks.diagnostics.first()
    );
}

/// convert-b-04
#[tokio::test(flavor = "multi_thread")]
async fn each_citations_page_stays_with_its_own_source() {
    let made = converted!(to_latex(
        "Seen @smith[p. 5] @jones[p. 9] before.\n#bibliography(\"refs.bib\")\n"
    ));
    assert!(
        made.text.contains('9') && !made.text.contains("[p. 5]{smith,jones}"),
        "{}",
        made.text
    );
    assert!(
        made.text.contains("p. 9") || made.text.contains("[9]"),
        "{}",
        made.text
    );
}

/// The columns of the first `tabular` in the LaTeX.
fn columns(text: &str) -> usize {
    let spec = text
        .split_once("\\begin{tabular}{")
        .map(|(_, t)| t.split_once("}\n").map_or(t, |(spec, _)| spec))
        .unwrap_or_default();
    spec.chars().filter(|c| "lcrpX".contains(*c)).count()
}

/// convert-b-06
#[tokio::test(flavor = "multi_thread")]
async fn a_table_of_equal_columns_keeps_them() {
    for spec in ["(auto,) * 3", "n"] {
        let made = converted!(to_latex(&format!(
            "#let n = 3\n#table(columns: {spec}, [Aa], [Bb], [Cc], [Dd], [Ee], [Ff])\n"
        )));
        assert_eq!(columns(&made.text), 3, "columns: {spec}\n{}", made.text);
    }
}

/// convert-b-07
#[tokio::test(flavor = "multi_thread")]
async fn a_table_filled_from_a_variable_does_not_stop_the_conversion() {
    let made = converted!(to_latex(
        "#let rows = ([Aa], [Bb], [Cc], [Dd])\nBefore the table.\n\n#table(columns: 2, ..rows)\n"
    ));
    assert!(made.text.contains("Before the table"), "{}", made.text);
}

/// convert-b-08
#[tokio::test(flavor = "multi_thread")]
async fn two_pictures_named_beside_the_document_are_found() {
    let made = converted!(to_latex(
        "#figure(grid(columns: 2, image(\"a.png\"), image(\"b.png\")), caption: [Two])\n"
    ));
    assert!(
        !made.text.contains("Picture not converted"),
        "{}",
        made.notes
    );
}

/// convert-b-09
#[tokio::test(flavor = "multi_thread")]
async fn two_tables_side_by_side_are_kept() {
    let made = converted!(to_latex(
        "#grid(columns: 2, [#figure(table(columns: 2, [cat], [dog]), caption: [A])], [#figure(table(columns: 2, [fox], [hen]), caption: [B])])\n"
    ));
    for word in ["cat", "dog", "fox", "hen"] {
        assert!(made.text.contains(word), "{word} is gone:\n{}", made.text);
    }
}

/// convert-b-10
#[tokio::test(flavor = "multi_thread")]
async fn figures_and_lists_in_a_grid_compile() {
    for source in [
        "#grid(columns: 2, figure(image(\"a.png\"), caption: [A]), figure(image(\"b.png\"), caption: [B]))\n",
        "#grid(columns: (1fr, 1fr), [Some words.\n- one\n- two\n], [Other words.])\n",
    ] {
        let made = converted!(to_latex(source));
        assert!(
            made.result.checks.compiles,
            "{source}{:?}",
            made.result.checks.diagnostics.first()
        );
    }
}

/// convert-b-11
#[tokio::test(flavor = "multi_thread")]
async fn pseudocode_in_another_style_keeps_its_lines() {
    for (what, body) in [
        ("numbered", "1. Feed the wombat\n2. Feed the quokka"),
        (
            "a plain sentence",
            "First feed the wombat.\n\n+ Feed the quokka",
        ),
        (
            "a list in brackets",
            "#enum[Feed the wombat][Feed the quokka]",
        ),
    ] {
        let made = converted!(to_latex(&format!(
            "#figure(kind: \"algorithm\", supplement: [Algorithm], [\n{body}\n], caption: [Zoo])\n"
        )));
        assert!(
            made.text.contains("wombat") && made.text.contains("quokka"),
            "{what}: words {:?}, notes:\n{}\n{}",
            made.result.checks.words,
            made.notes,
            made.text
        );
    }
}

/// B-316
#[tokio::test(flavor = "multi_thread")]
async fn code_outside_a_figure_compiles() {
    let made = converted!(to_latex(
        "= Code\n\nBefore.\n\n```\nplain wombat\n```\n\n```python\nprint(\"quokka\") # 5 % 3\n```\n\n\
         ```rust\nfn numbat() {}\n```\n\n````yaml\nbilby: ```\n````\n\n```cs\nint potoroo;\n```\n\n\
         - A step: ```c\n  int dunnart;\n  ``` and more.\n\n#raw(\"let kowari = 1\", block: true, lang: \"js\")\n\n\
         ```py\n# é\n```\n\nAfter `x` and `é`.\n"
    ));
    assert!(
        made.result.checks.ok,
        "{:?}\n{}",
        made.result.checks, made.text
    );
    for code in [
        "\nplain wombat\n",
        "\nprint(\"quokka\") # 5 % 3\n",
        "\nfn numbat() {}\n",
        "\nbilby: ```\n",
        "\nint potoroo;\n",
        "\nint dunnart;\n",
        "\nlet kowari = 1\n",
        "\n# é\n",
    ] {
        assert!(made.text.contains(code), "{code} is gone:\n{}", made.text);
    }
}

// B-160, B-318
#[tokio::test(flavor = "multi_thread")]
async fn a_citations_page_is_written_as_text_not_as_code() {
    let made = converted!(to_latex(
        "As in @smith[pp. 5 & 6, 50% of it]. Then @smith[*chap* 3_a, #emph[ibid] x\\]y] and #cite(<jones>, supplement: [p. 3 & 50%], form: \"prose\"). Two: @smith[p. 1 & 2] @jones[50%].\n\n#figure(table(columns: 1, [a]), caption: [Per @smith[p. 9 & 10].])\n\n#cite(<jones>, supplement: \"p. 7 #\")\n\n#bibliography(\"refs.bib\")\n"
    ));
    assert!(made.result.checks.ok, "{}\n{}", made.notes, made.text);
    for cited in [
        r"\parencite[pp. 5 \& 6, 50\% of it]{smith}",
        r"\parencite[{\textbf{chap} 3\_a, \emph{ibid} x{]}y}]{smith}",
        r"\textcite[p. 3 \& 50\%]{jones}",
        r"\parencites[p. 1 \& 2]{smith}[50\%]{jones}",
        r"\caption{Per \parencite[p. 9 \& 10]{smith}.}",
        r"\parencite[p. 7 \#]{jones}",
    ] {
        assert!(made.text.contains(cited), "{cited}\n{}", made.text);
    }
}

// B-161
#[tokio::test(flavor = "multi_thread")]
async fn code_keeps_its_language_and_its_backticks() {
    let made = converted!(to_latex(
        "#figure(\n```c++\nint main() { return 0; } // 50%\n```, caption: [Cpp])\n\nText with ```c++ int x;``` and ``` y ` z ``` inline.\n\n#figure(kind: raw, caption: [Bracketed])[\n  ```c#\n  int y;\n  ```\n]\n"
    ));
    assert!(made.result.checks.ok, "{}\n{}", made.notes, made.text);
    for code in [
        "[language=C++, caption={Cpp}]\nint main() { return 0; } // 50%\n",
        r"\lstinline|int x;|",
        r"\lstinline|y ` z |",
        "[language={[Sharp]C}, caption={Bracketed}]\nint y;\n",
    ] {
        assert!(made.text.contains(code), "{code}\n{}", made.text);
    }
}

// B-162
#[tokio::test(flavor = "multi_thread")]
async fn a_cell_stands_where_the_table_says() {
    let made = converted!(to_latex(
        "#table(columns: 3, table.cell(x: 2, y: 0)[Last], [One], [Two], [a], [b], [c])\n\n#table(columns: 3, stroke: none, table.header([A], [B], [C]), table.cell(x: 1)[mid], [p], table.cell(y: 3)[row three], [red], [right], [z], table.footer([end]))\n"
    ));
    assert!(made.result.checks.ok, "{}\n{}", made.notes, made.text);
    for row in [
        "One & Two & Last",
        "A & B & C",
        "p & mid & red",
        "right & z & ",
        "row three & ",
        "end & ",
    ] {
        assert!(made.text.contains(row), "{row}\n{}", made.text);
    }
}

// B-163
#[tokio::test(flavor = "multi_thread")]
async fn the_pages_rules_are_written_or_noted() {
    let made = converted!(to_latex(
        "#set page(paper: \"a5\", margin: (left: 3cm, right: 2cm, top: 1cm), columns: 2, flipped: true, header: [Draft & notes #h(1fr)Ann], footer: align(center)[Page #context counter(page).display()])\n#set text(font: \"Georgia\", fill: red)\n#show \"foo\": [bar]\n#show heading: set text(fill: blue)\n#set heading(numbering: \"1.1\")\n= One\nWords here.\n#set text(fill: green)\nMore words.\n"
    ));
    assert!(made.result.checks.ok, "{}\n{}", made.notes, made.text);
    for kept in [
        "a5paper,landscape,twocolumn]",
        "margin=25mm,left=3cm,right=2cm,top=1cm]",
        r"\fancyhead[L]{Draft \& notes \hfill{}Ann}",
        r"\fancyfoot[C]{Page \thepage}",
    ] {
        assert!(made.text.contains(kept), "{kept}\n{}", made.text);
    }
    for (line, rule) in [
        (2, "#set text(font: \"Georgia\", fill: red)"),
        (3, "#show \"foo\": [bar]"),
        (4, "#show heading: set text(fill: blue)"),
        (8, "#set text(fill: green)"),
    ] {
        let note = made.result.notes.iter().find(|n| n.text.contains(rule));
        assert_eq!(note.expect(rule).line, Some(line), "{rule}");
    }
    assert!(!made.notes.contains("#set heading"), "{}", made.notes);
}

#[tokio::test(flavor = "multi_thread")]
async fn margins_by_the_spine_compile() {
    let made = converted!(to_latex(
        "#set page(margin: (inside: 3cm, rest: 2cm))\n= One\nWords here.\n"
    ));
    assert!(made.result.checks.ok, "{}\n{}", made.notes, made.text);
    assert!(
        made.text.contains("[margin=2cm,twoside,inner=3cm]"),
        "{}",
        made.text
    );
}

// B-317
#[tokio::test(flavor = "multi_thread")]
async fn russian_ukrainian_and_greek_compile_with_pdflatex() {
    for (lang, babel, text) in [
        ("ru", "russian", "Привет, мир"),
        ("uk", "ukrainian", "Їжак і ґанок"),
        ("el", "greek", "Γειά σου Κόσμε"),
        ("en", "australian", "The words мир and κόσμος"),
    ] {
        let source = format!(
            "#set text(lang: \"{lang}\")\n#outline()\n= {text}\n{text}: *{text}*, _{text}_, `{text}`, café. See @smith.\n\n#bibliography(\"refs.bib\")\n"
        );
        let made = converted!(to_latex_by(LatexEngine::PdfLatex, &source));
        assert!(
            made.result.checks.ok,
            "{lang}: {:?}\n{}",
            made.result.checks, made.text
        );
        assert!(
            made.text.contains(&format!("[{babel}]{{babel}}")),
            "{}",
            made.text
        );
    }
}

// B-335: \cref's own words, which cleveref has for some languages only
#[tokio::test(flavor = "multi_thread")]
async fn references_are_worded_in_the_documents_language() {
    for (lang, kept) in [
        (
            "fr",
            &["[french,capitalise,noabbrev]{cleveref}", "{Liste}"][..],
        ),
        (
            "ru",
            &["[russian,capitalise,noabbrev]{cleveref}", "{Листинг}"],
        ),
        (
            "el",
            &[
                "\\crefname{section}{Κεφάλαιο}{Κεφάλαιο}",
                "\\crefname{equation}{Εξίσωση}{Εξίσωση}",
                "\\crefname{figure}{\\figurename}{\\figurename}",
                "{Παράθεση}",
            ],
        ),
        ("pl", &["\\crefname{section}{Rozdział}{Rozdział}"]),
        ("zh", &["\\crefname{figure}{图}{图}", "{和}"]),
    ] {
        let source = format!(
            "#set text(lang: \"{lang}\")\n#set heading(numbering: \"1.\")\n#set math.equation(numbering: \"(1)\")\n= One <s>\n{}#figure(rect(), caption: [A]) <a>\n#figure(rect(), caption: [B]) <b>\n#figure(```py x = 1```, caption: [C]) <c>\n$ x = 1 $ <e>\nSee @s, @a @b, @c and @e.\n",
            if lang == "zh" { "中文\n" } else { "" }
        );
        for engine in [LatexEngine::PdfLatex, LatexEngine::XeLatex] {
            if lang == "zh" && engine == LatexEngine::PdfLatex {
                continue;
            }
            let made = converted!(to_latex_by(engine, &source));
            assert!(
                made.result.checks.ok,
                "{lang}: {:?}\n{}",
                made.result.checks, made.text
            );
            for words in kept {
                assert!(made.text.contains(words), "{lang}: {words}\n{}", made.text);
            }
        }
    }
    let made = converted!(to_latex("= One <s>\nSee @s.\n"));
    assert!(
        made.text.contains("[capitalise,noabbrev]{cleveref}") && !made.text.contains("\\crefname"),
        "{}",
        made.text
    );
}

// B-336
#[tokio::test(flavor = "multi_thread")]
async fn a_centred_picture_outside_a_figure_stays_centred() {
    let made = converted!(to_latex(
        "Before.\n\n#align(center, image(\"a.png\", width: 40%))\n\nMiddle.\n\n#align(center)[#image(\"b.png\")]\n\n#align(right, image(\"a.png\"))\n\n#image(\"a.png\")\n\nAfter.\n"
    ));
    assert!(
        made.result.checks.ok,
        "{:?}\n{}",
        made.result.checks, made.text
    );
    // each on its own side, and the one with no alignment as it was
    let flat = made.text.split_whitespace().collect::<Vec<_>>().join(" ");
    for (env, picture) in [("center", "a"), ("center", "b"), ("flushright", "a")] {
        let set = regex::Regex::new(&format!(
            r"\\begin\{{{env}\}} \{{*\\includegraphics\[[^\]]*\]\{{{picture}\.png\}}\}}* \\end\{{{env}\}}"
        ))
        .unwrap();
        assert_eq!(
            set.find_iter(&flat).count(),
            1,
            "{env} {picture}\n{}",
            made.text
        );
    }
    assert_eq!(
        flat.matches("\\includegraphics[").count(),
        4,
        "{}",
        made.text
    );
}

// B-319
#[tokio::test(flavor = "multi_thread")]
async fn captioned_code_beyond_ascii_compiles_with_every_engine() {
    for engine in [LatexEngine::PdfLatex, LatexEngine::XeLatex] {
        let made = converted!(to_latex_by(
            engine,
            "#figure(```python\nprint(\"Привет ≤ é → κ ☃\") # ключ\n```, caption: [Код]) <c>\n\nSee @c and ```py x = \"é\"```.\n"
        ));
        assert!(
            made.result.checks.ok,
            "{engine:?}: {:?}\n{}",
            made.result.checks, made.text
        );
        assert!(
            made.text.contains(
                "[language=Python, caption={Код}, label={c}]\nprint(\"Привет ≤ é → κ ☃\") # ключ\n"
            ),
            "{}",
            made.text
        );
        assert!(made.notes.contains("each of these: ☃."), "{}", made.notes);
    }
}

/// A project with these files, its main one converted.
async fn project(main: &str, files: &[(&str, &str)]) -> Option<Result<Converted, ConvertError>> {
    let _slot = SLOTS.acquire().await.unwrap();
    let tools = match support::latex_tools() {
        Ok(tools) => tools,
        Err(reason) => {
            support::skipped(&reason);
            return None;
        }
    };
    let root = tempfile::tempdir().unwrap();
    pictures(root.path());
    for (rel, text) in files {
        let path = root.path().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    Some(converted_at(root.path(), main, &tools).await)
}

// B-172
#[tokio::test(flavor = "multi_thread")]
async fn citations_are_kept_wherever_the_bibliography_is_named() {
    const LEE: &str = "@book{lee,author={Lee, Cy},title={Three},year={2022},publisher={P}}\n";
    let made = converted!(project(
        "paper/main.typ",
        &[
            (
                "paper/main.typ",
                "= A\nSee @smith and @lee.\n#include \"end.typ\"\n"
            ),
            (
                "paper/end.typ",
                "#bibliography((\"../refs.bib\", \"more.bib\"), style: \"ieee\")\n"
            ),
            ("paper/more.bib", LEE),
        ]
    ));
    assert!(
        made.result.checks.ok,
        "{:?}\n{}",
        made.result.checks, made.text
    );
    for kept in [r"\parencite{smith}", r"\parencite{lee}", "style=ieee"] {
        assert!(made.text.contains(kept), "{kept}\n{}", made.text);
    }
    let made = converted!(project(
        "main.typ",
        &[
            (
                "main.typ",
                "= A\nSee @lee.\n#bibliography((\"works.yml\", \"gone.bib\"))\n"
            ),
            (
                "works.yml",
                "lee:\n  type: book\n  title: Three\n  author: Lee, Cy\n  date: 2022\n"
            ),
        ]
    ));
    assert!(!made.result.checks.ok);
    assert!(
        made.notes
            .contains("works.yml is in Typst’s own YAML format"),
        "{}",
        made.notes
    );
}

// B-173
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn an_oddly_named_file_and_a_linked_folder_do_not_stop_a_conversion() {
    let _slot = SLOTS.acquire().await.unwrap();
    let tools = match support::latex_tools() {
        Ok(tools) => tools,
        Err(reason) => return support::skipped(&reason),
    };
    let (root, away) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    pictures(root.path());
    pictures(away.path());
    let write = |rel: &str, text: &str| std::fs::write(root.path().join(rel), text).unwrap();
    write("Screenshot 10:32.png", "x");
    write("a\\b.txt", "x");
    write("main.typ", "= A\n#image(\"figs/a.png\")\n");
    write(
        "main.tex",
        "\\documentclass{article}\\usepackage{graphicx}\\begin{document}\\section{A}\\includegraphics{figs/a.png}\\end{document}",
    );
    let link =
        |to: &Path, rel: &str| std::os::unix::fs::symlink(to, root.path().join(rel)).unwrap();
    link(away.path(), "figs");
    link(root.path(), "loop");
    // private things beside a linked picture, and a folder the document doesn't use at all
    let private = tempfile::tempdir().unwrap();
    std::fs::write(away.path().join("bank.png"), "x").unwrap();
    std::fs::write(private.path().join("id_rsa"), "x").unwrap();
    link(private.path(), "keys");
    link(&private.path().join("id_rsa"), "one.dat");
    link(Path::new("/nowhere/at/all"), "broken.txt");
    for main in ["main.typ", "main.tex"] {
        let made = converted_at(root.path(), main, &tools).await.unwrap();
        assert!(
            made.result.checks.ok,
            "{:?}\n{}",
            made.result.checks, made.text
        );
        assert!(made.staging.path().join("figs/a.png").is_file());
        assert!(made.staging.path().join("Screenshot 10:32.png").is_file());
        let note = made.result.notes.iter().find(|n| n.file == "broken.txt");
        assert!(note.is_some(), "{}", made.notes);
        assert!(!made.staging.path().join("loop").exists());
        for (kept_out, link) in [
            ("figs/bank.png", "figs"),
            ("keys/id_rsa", "keys"),
            ("one.dat", "one.dat"),
        ] {
            assert!(!made.staging.path().join(kept_out).exists(), "{kept_out}");
            let note = made.result.notes.iter().find(|n| n.file == link);
            assert!(
                note.is_some_and(|n| n.text.contains("outside the project")),
                "{link}: {}",
                made.notes
            );
        }
    }
}

// B-170, B-174
#[tokio::test(flavor = "multi_thread")]
async fn files_brought_in_by_any_command_are_kept() {
    let made = converted!(project(
        "main.tex",
        &[
            (
                "main.tex",
                "\\documentclass{article}\n\\usepackage{subfiles,import,graphicx}\n% a long comment before the macros: \\input{gone} and 50 % more\n\\newcommand{\\early}{Early}\n\\input{macros} % after\n\\begin{document}\n\\section{Main}\n\\early{} \\bilby.\n\\subfile{sub/one}\n\\import{part/}{two}\n\\subimport{part/}{three.tex}\nEnd.\n\\end{document}\n"
            ),
            ("macros.tex", "\\newcommand{\\bilby}{Bilby text}\n"),
            (
                "sub/one.tex",
                "\\documentclass[../main]{subfiles}\n\\begin{document}\n\\section{Sub}\\label{sub}\nWombat text.\n\\end{document}\n"
            ),
            (
                "part/two.tex",
                "Quokka text, see \\ref{sub}.\n\n\\includegraphics{pic}\n\n\\input{deep/five}\n"
            ),
            ("part/three.tex", "Numbat text.\n"),
            ("part/deep/five.tex", "Kowari text.\n"),
            (
                "part/pic.svg",
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"9\" height=\"9\"/>"
            ),
        ]
    ));
    assert!(
        made.result.checks.ok,
        "{:?}\n{}",
        made.result.checks, made.notes
    );
    assert!(made.text.contains("Early Bilby text."), "{}", made.text);
    let read = |rel: &str| std::fs::read_to_string(made.staging.path().join(rel)).unwrap();
    assert_eq!(read("sub/one.typ").trim(), "= Sub <sub>\n\nWombat text.");
    assert!(read("part/two.typ").contains("image(\"/part/pic.svg\""));
    assert!(read("part/deep/five.typ").contains("Kowari text."));
    assert!(read("part/three.typ").contains("Numbat text."));
    assert!(made.result.notes.is_empty(), "{}", made.notes);
}

// B-171
#[tokio::test(flavor = "multi_thread")]
async fn an_unnumbered_theorem_takes_no_number_and_its_star_no_harm() {
    let made = converted!(to_typst(
        "\\usepackage{amsthm}\\newtheorem{theorem}{Theorem}[section]\\newtheorem*{theorem*}{Theorem}\\theoremstyle{remark}\\newtheorem*{remark}{Remark}",
        "\\begin{theorem}\\label{t}One.\\end{theorem}\n\\begin{theorem*}Starred.\\end{theorem*}\n\\begin{remark}[Named]Three.\\end{remark}\n\\begin{theorem}Two, by \\ref{t}.\\end{theorem}"
    ));
    assert!(made.result.checks.ok, "{}\n{}", made.notes, made.text);
    for typst in [
        "#let theorem = theorem-like([Theorem], body-style: emph)\n",
        "#let theorem-star = theorem-like([Theorem], body-style: emph, number: none)\n",
        "#let remark = theorem-like([Remark], head-style: emph, number: none)\n",
        "#theorem-star[Starred.]",
        "numbering: number, outlined: false",
    ] {
        assert!(made.text.contains(typst), "{typst}\n{}", made.text);
    }
    let back = converted!(to_latex(&made.text));
    assert!(back.result.checks.ok, "{}\n{}", back.notes, back.text);
    assert!(
        back.text.contains("\\newtheorem*{remark}{Remark}"),
        "{}",
        back.text
    );
}

// B-175
#[tokio::test(flavor = "multi_thread")]
async fn a_picture_shown_as_code_stays_code() {
    let shown = "\\begin{tikzpicture}\n\\draw (0,0) -- (1,1);\n\\end{tikzpicture}\n\\begin{figure}\\includegraphics{x}\\caption{\\cite{y}}\\end{figure}\n\\begin{equation}a\\label{e}\\end{equation}";
    let made = converted!(to_typst(
        "\\usepackage{tikz}",
        &format!(
            "\\begin{{verbatim}}\n{shown}\n\\end{{verbatim}}\nInline \\verb|\\begin{{tikzpicture}}\\end{{tikzpicture}}| too."
        )
    ));
    assert!(
        made.result.checks.ok,
        "{:?}\n{}",
        made.result.checks, made.text
    );
    assert!(
        made.text.contains(&format!("```\n{shown}\n```")),
        "{}",
        made.text
    );
    assert!(
        made.text
            .contains("`\\begin{tikzpicture}\\end{tikzpicture}`"),
        "{}",
        made.text
    );
}

// B-164, B-165
#[tokio::test(flavor = "multi_thread")]
async fn cases_letters_and_maths_in_text_stay_maths() {
    let made = converted!(to_typst(
        "\\usepackage{amsmath,mathtools}",
        "$x \\text{ if $y>0$ and } z$, $\\mbox{when \\(k\\) is}$, $\\text{cost \\$5}$.\n\\[ f = \\begin{dcases} \\frac{1}{2} & \\text{if $x>0$}\\\\ 0 & \\text{\\emph{else}}\\end{dcases} \\]\n\\[ \\begin{rcases} a\\\\ b\\end{rcases} = \\begin{cases*} 1 & if $x$ \\\\ 2 & else\\end{cases*} \\]\n\\[ 𝑥^2 + 𝛼 \\]"
    ));
    assert!(made.result.checks.ok, "{}\n{}", made.notes, made.text);
    for maths in [
        "$x \" if \" y > 0 \" and \" z$, $\"when \" k \" is\"$, $\"cost $5\"$",
        "f = cases(display(1/2) & display(\"if \" x > 0), display(0) & display(\"else\"))",
        "lr(mat(delim: #none, align: #left, a; b)}) = cases(1 & \"if \" x, 2 & \"else\")",
        "𝑥^2 + 𝛼",
    ] {
        assert!(made.text.contains(maths), "{maths}\n{}", made.text);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_equation_typst_cannot_have_is_printed_as_latex_and_noted() {
    let made = converted!(to_typst(
        "\\usepackage{amsmath}",
        "Before.\n\\[ \\begin{zoo} \\frac{1}{2} \\end{zoo} \\]\nAfter $\\begin{zoo} b \\end{zoo}$ it."
    ));
    assert!(made.result.checks.compiles, "{}\n{}", made.notes, made.text);
    assert!(
        made.text
            .contains("$ #raw(\"\\\\begin{zoo} \\\\frac{1}{2} \\\\end{zoo}\") $"),
        "{}",
        made.text
    );
    let noted = |n: &&spectrum_convert::Note| n.text.contains("can’t write this equation");
    assert_eq!(
        made.result.notes.iter().filter(noted).count(),
        2,
        "{}",
        made.notes
    );
}

// B-176
#[tokio::test(flavor = "multi_thread")]
async fn a_tag_stands_where_the_number_would() {
    let made = converted!(to_typst(
        "\\usepackage{amsmath}",
        "\\begin{equation}a = b \\tag{B}\\label{q}\\end{equation}\n\\begin{align}a &= b \\tag*{X}\\\\ c &= d \\label{r}\\end{align}\n\\[ x = y \\tag{$\\star$} \\]\nSee \\eqref{q} and \\eqref{r}."
    ));
    assert!(made.result.checks.ok, "{}\n{}", made.notes, made.text);
    for maths in [
        "#math.equation(block: true, numbering: _ => [(B)], $ a = b $) <q>#counter(math.equation).update(n => n - 1)",
        "numbering: _ => [X], $ a &= b $)",
        "$ c &= d $ <r>",
        "numbering: _ => [$\"(\"star.op\")\"$], $ x = y $)",
    ] {
        assert!(made.text.contains(maths), "{maths}\n{}", made.text);
    }
    let back = converted!(to_latex(&made.text));
    assert!(back.text.contains("a = b \\tag{B}"), "{}", back.text);
    assert!(back.text.contains("\\tag*{X}"), "{}", back.text);
    assert!(back.result.checks.ok, "{}\n{}", back.notes, back.text);
}

// B-166, B-167
#[tokio::test(flavor = "multi_thread")]
async fn multiplied_units_and_words_after_a_number_stay_what_they_are() {
    let made = converted!(to_typst(
        "\\usepackage{siunitx}",
        "\\qty{2}{\\metre\\second}, \\qty{3}{\\kilo\\watt\\hour}, \\qty{1}{\\kilogram\\metre\\per\\second\\squared}, \\qty{4}{\\tesla\\metre}, \\qty{5}{\\pascal\\cubic\\metre}, $x = \\qty{6}{\\milli\\pascal\\second}$."
    ));
    assert!(made.result.checks.ok, "{}\n{}", made.notes, made.text);
    let typed = "2~m·s, 3~kWh, 1~kg·m/s², 4~T·m, 5~Pa·m³, $x = 6 thin \"mPas\"$.";
    assert!(made.text.contains(typed), "{}", made.text);
    let back = converted!(to_latex(&made.text));
    assert!(back.result.checks.ok, "{}\n{}", back.notes, back.text);
    for unit in [
        "\\qty{2}{\\metre\\second}",
        "\\qty{3}{\\kilo\\watt\\hour}",
        "\\tesla\\metre}",
        "\\pascal\\metre\\cubed}",
        "\\milli\\pascal\\second}",
    ] {
        assert!(back.text.contains(unit), "{unit}\n{}", back.text);
    }
    let words = converted!(to_latex(
        "Has 16~bits, 3~mins, 4 cats, 5~mask, 2~m²K, 7~N·m and 8~kHz."
    ));
    let made = "Has 16~bits, 3~mins, 4 cats, 5~mask, \\qty{2}{\\metre\\squared\\kelvin}, \\qty{7}{\\newton\\metre} and \\qty{8}{\\kilo\\hertz}.";
    assert!(words.text.contains(made), "{}", words.text);
}

// B-169, and a picture of no figure, which was looked for where LaTeX runs
#[tokio::test(flavor = "multi_thread")]
async fn a_picture_is_found_both_ways_whatever_its_name_and_folder() {
    let made = converted!(project(
        "main.typ",
        &[
            (
                "main.typ",
                "= A\n\n#figure(image(\"50% duty.png\"), caption: [One])\n\nText.\n\n#image(\"/a#2.png\", width: 3cm)\n\n#include \"parts/one.typ\"\n"
            ),
            (
                "parts/one.typ",
                "#image(\"../b.png\")\n\n#image(\"/50% duty.png\")\n"
            ),
        ]
    ));
    assert!(made.result.checks.ok, "{}\n{}", made.notes, made.text);
    let back = converted!(project(
        "main.tex",
        &[("main.tex", &made.text), ("parts/one.tex", "Text.")]
    ));
    assert!(back.result.checks.ok, "{}\n{}", back.notes, back.text);
    for image in ["image(\"/50% duty.png\"", "image(\"/a#2.png\""] {
        assert!(back.text.contains(image), "{image}\n{}", back.text);
    }
}

// B-320
const SPREAD_CODE: &str = "def quoll():\n\n\n\n    return 1  \n\n\n\ndef bettong():";

#[tokio::test(flavor = "multi_thread")]
async fn code_keeps_its_blank_lines_in_typst() {
    let body = format!(
        "One.\n\n\n\nTwo.\n\\begin{{verbatim}}\n{SPREAD_CODE}\n\\end{{verbatim}}\n\
         \\begin{{lstlisting}}[language=Python]\n{SPREAD_CODE}\n\\end{{lstlisting}}\n\
         \\begin{{lstlisting}}[language=Python, caption={{A listing}}, label={{lst:a}}]\n{SPREAD_CODE}\n\\end{{lstlisting}}\nSee \\ref{{lst:a}}.\n"
    );
    let made = converted!(to_typst("\\usepackage{listings}\n", &body));
    assert!(
        made.result.checks.ok,
        "{:?}\n{}",
        made.result.checks, made.text
    );
    // the one in a figure is indented, which Typst takes off again
    let flush = |text: &str| {
        text.lines()
            .map(str::trim_start)
            .collect::<Vec<_>>()
            .join("\n")
    };
    let (text, code) = (flush(&made.text), flush(SPREAD_CODE));
    assert_eq!(text.matches(&code).count(), 3, "{}", made.text);
    assert!(made.text.contains("One.\n\nTwo."), "{}", made.text);
}

#[tokio::test(flavor = "multi_thread")]
async fn code_keeps_its_blank_lines_in_latex() {
    let made = converted!(to_latex(&format!(
        "One.\n\n\n\nTwo.\n\n```\n{SPREAD_CODE}\n```\n\n```python\n{SPREAD_CODE}\n```\n\n\
         #figure(\n  ```python\n{SPREAD_CODE}\n  ```,\n  caption: [A listing],\n) <lst:a>\n\nSee @lst:a.\n"
    )));
    assert!(
        made.result.checks.ok,
        "{:?}\n{}",
        made.result.checks, made.text
    );
    assert_eq!(made.text.matches(SPREAD_CODE).count(), 3, "{}", made.text);
    assert!(made.text.contains("One.\n\nTwo."), "{}", made.text);
}

// B-339
#[tokio::test(flavor = "multi_thread")]
async fn text_in_the_middle_or_on_the_right_stays_there() {
    let made = converted!(to_latex(
        "#align(center)[A centred *quokka*.]\n\n#align(right)[Sydney \\ 3 May]\n\n\
         #align(center, text(size: 14pt)[Big wombat])\n\n#align(center)[\n  First bilby.\n\n  Second bilby.\n]\n\n\
         + An item\n\n  #align(center)[in the list]\n\n  Still in it.\n\n+ #align(right)[bettong]\n\n  - deeper\n\n    #align(center)[down there]\n\n+ Last\n\n\
         #align(left)[A plain numbat.]\n"
    ));
    assert!(
        made.result.checks.ok,
        "{:?}\n{}",
        made.result.checks, made.text
    );
    let flat = made.text.split_whitespace().collect::<Vec<_>>().join(" ");
    for set in [
        "\\begin{center} A centred \\textbf{quokka}. \\end{center}",
        "\\begin{flushright} Sydney\\\\ 3 May \\end{flushright}",
        "\\begin{center} Big wombat \\end{center}",
        "\\begin{center} First bilby. Second bilby. \\end{center}",
        "\\begin{center} in the list \\end{center} Still in it. \\item",
        "\\begin{flushright} bettong \\end{flushright}",
        "\\begin{center} down there \\end{center} \\end{itemize}",
    ] {
        assert!(flat.contains(set), "{set}\n{}", made.text);
    }
    assert_eq!(flat.matches("\\begin{center}").count(), 5, "{}", made.text);
    assert_eq!(
        flat.matches("\\begin{enumerate}").count(),
        1,
        "{}",
        made.text
    );
}

// B-339: `center` in a cell, a caption or a title doesn't compile, a picture's (since B-336) neither
#[tokio::test(flavor = "multi_thread")]
async fn what_is_aligned_inside_a_line_compiles() {
    let made = converted!(to_latex(
        "= #align(center)[Quolls]\n\n\
         #table(columns: 2, [#align(center)[numbat]], align(right)[dunnart], [#align(center, image(\"a.png\"))], [z])\n\n\
         #grid(columns: (1fr, 1fr), align(left)[left potoroo], [#align(right)[right potoroo]])\n\n\
         #grid(columns: (1fr, auto), [Ann], [#align(right)[2026]])\n\n\
         #figure(image(\"a.png\"), caption: [#align(center)[A capped quoll]])\n\n\
         Text#footnote[#align(right)[noted]] and #box(align(center)[in a box]) and #box[#align(center)[boxed]] here.\n"
    ));
    assert!(
        made.result.checks.ok,
        "{:?}\n{}",
        made.result.checks, made.text
    );
    for word in [
        "numbat",
        "dunnart",
        "right potoroo",
        "2026",
        "A capped quoll",
        "noted",
        "boxed",
    ] {
        assert!(made.text.contains(word), "{word}\n{}", made.text);
    }
}
