//! 2.8.1's `floats.check.ts` cases for placing blocks and adding packages, and the menu per language.

use super::*;
use std::collections::HashSet;
use std::path::PathBuf;

fn lines(parts: &[&str]) -> String {
    parts.join("\n")
}

fn labels(language: Option<Language>) -> Vec<&'static str> {
    insert_entries(language)
        .into_iter()
        .map(|e| match e {
            InsertEntry::Item(i) => {
                spectrum_i18n::Message::text(i.label, spectrum_i18n::Locale::EnAu)
            }
            InsertEntry::Figure => "Figure…",
            InsertEntry::Table => "Table…",
            InsertEntry::Diagram => "Draw a diagram…",
            InsertEntry::Separator => "-",
        })
        .collect()
}

#[test]
fn each_language_has_its_own_menu() {
    assert_eq!(
        labels(Some(Language::Latex)),
        [
            "Section",
            "Subsection",
            "Subsubsection",
            "-",
            "Itemize",
            "Enumerate",
            "Equation",
            "Algorithm",
            "-",
            "Figure…",
            "Table…",
            "Draw a diagram…",
            "Code listing",
            "-",
            "Citation",
            "Reference",
            "Label",
            "Footnote",
            "Comment",
            "Link"
        ]
    );
    assert_eq!(labels(None), labels(Some(Language::Bibtex)));
    let typst = labels(Some(Language::Typst));
    for want in [
        "Heading",
        "List",
        "Block maths",
        "Code block",
        "Strong",
        "Footnote",
        "Comment",
        "Reference",
        "Figure…",
        "Table…",
    ] {
        assert!(typst.contains(&want), "Typst lacks {want}");
    }
    let markdown = labels(Some(Language::Markdown));
    for want in [
        "Heading",
        "Link",
        "Block maths",
        "Code block",
        "Footnote",
        "Comment",
        "Figure…",
    ] {
        assert!(markdown.contains(&want), "Markdown lacks {want}");
    }
    // every item's selection is in its text
    for language in [Language::Latex, Language::Typst, Language::Markdown] {
        for entry in insert_entries(Some(language)) {
            if let InsertEntry::Item(i) = entry {
                assert!(i.text.contains(i.select), "{:?}", i.label);
            }
        }
    }
}

/// `|` the cursor, `^` the end of a selection.
fn at(text: &str, layout: InsertLayout) -> String {
    let block = "\\begin{x}\n    y\n\\end{x}";
    let from = text.find('|').unwrap();
    let doc = text.replace(['|', '^'], "");
    let to = text.find('^').map_or(from, |i| i - 1);
    let (range, insert) = layout_insert(&doc, from, to, block, layout);
    format!("{}{insert}{}", &doc[..range.start], &doc[range.end..])
}

#[test]
fn a_float_goes_on_lines_of_its_own() {
    let f = InsertLayout::Float;
    assert_eq!(at("a\n|\nb", f), "a\n\\begin{x}\n    y\n\\end{x}\nb");
    assert_eq!(
        at("\\begin{document}\n    |\n", f),
        "\\begin{document}\n    \\begin{x}\n        y\n    \\end{x}\n"
    );
    assert_eq!(
        at("    |text", f),
        "    \\begin{x}\n        y\n    \\end{x}\n    text"
    );
    assert_eq!(
        at("  |  text", f),
        "    \\begin{x}\n        y\n    \\end{x}\n    text"
    );
    assert_eq!(
        at("    Some text.|", f),
        "    Some text.\n    \\begin{x}\n        y\n    \\end{x}"
    );
    assert_eq!(
        at("    one| two", f),
        "    one\n    \\begin{x}\n        y\n    \\end{x}\n     two"
    );
    assert_eq!(at("a |sel^ b", f), "a \n\\begin{x}\n    y\n\\end{x}\n b");
}

#[test]
fn snippets_take_the_line_indent_and_blocks_a_line_of_their_own() {
    assert_eq!(
        at("  ab|", InsertLayout::Inline),
        "  ab\\begin{x}\n      y\n  \\end{x}"
    );
    assert_eq!(
        at("ab|cd", InsertLayout::Block),
        "ab\n\\begin{x}\n    y\n\\end{x}\n\ncd"
    );
    assert_eq!(
        at("|", InsertLayout::Block),
        "\\begin{x}\n    y\n\\end{x}\n\n"
    );
}

#[test]
fn loaded_packages_skip_comments() {
    let got: Vec<_> = loaded_packages(
        "\\usepackage[margin=1in]{geometry}\n\\usepackage{amsmath, graphicx}\n% \\usepackage{float}\n\\RequirePackage{booktabs}",
    )
    .into_iter()
    .collect();
    assert_eq!(got, ["amsmath", "booktabs", "geometry", "graphicx"]);
    assert!(loaded_packages("50\\% \\usepackage{x}").contains("x"));
    assert!(!loaded_packages("\\\\% \\usepackage{x}").contains("x"));
}

#[test]
fn packages_go_after_the_last_usepackage() {
    let doc = lines(&[
        "\\documentclass{article}",
        "\\usepackage{amsmath,graphicx}",
        "% \\usepackage{float}",
        "",
        "\\begin{document}",
        "Hi",
        "\\end{document}",
    ]);
    let edit = add_packages(&doc, &["graphicx", "float", "booktabs"], false);
    assert_eq!(edit.added, ["float", "booktabs"]);
    assert_eq!(
        edit.source,
        lines(&[
            "\\documentclass{article}",
            "\\usepackage{amsmath,graphicx}",
            "\\usepackage{float}",
            "\\usepackage{booktabs}",
            "% \\usepackage{float}",
            "",
            "\\begin{document}",
            "Hi",
            "\\end{document}",
        ])
    );
    // idempotent: the second time adds nothing
    let again = add_packages(&edit.source, &["graphicx", "float", "booktabs"], false);
    assert_eq!(again.added, Vec::<String>::new());
    assert_eq!(again.source, edit.source);

    let titled = lines(&[
        "\\documentclass{article}",
        "\\usepackage{amsmath}",
        "\\title{T}",
        "\\begin{document}",
        "\\end{document}",
    ]);
    let got = add_packages(&titled, &["float"], false).source;
    assert_eq!(
        got.split('\n').skip(1).take(3).collect::<Vec<_>>(),
        ["\\usepackage{amsmath}", "\\usepackage{float}", "\\title{T}"]
    );
    let bare = lines(&[
        "\\documentclass{article}",
        "\\title{T}",
        "\\begin{document}",
    ]);
    let got = add_packages(&bare, &["float"], false).source;
    assert_eq!(
        got.split('\n').skip(1).take(2).collect::<Vec<_>>(),
        ["\\title{T}", "\\usepackage{float}"]
    );
}

#[test]
fn packages_go_into_the_style_guide_order() {
    let guided = lines(&[
        "\\documentclass{article}",
        "",
        "% References",
        "\\usepackage{biblatex}",
        "",
        "% Page",
        "\\usepackage[margin=25mm]{geometry}",
        "\\usepackage[australian]{babel}",
        "",
        "% Figures and tables",
        "\\usepackage{graphicx}",
        "\\usepackage{siunitx}",
        "\\sisetup{per-mode = symbol}",
        "",
        "% Links",
        "\\usepackage[hidelinks]{hyperref}",
        "\\hypersetup{pdflang = {en-AU}}",
        "\\usepackage{cleveref}",
        "",
        "\\begin{document}",
        "\\end{document}",
    ]);
    let ordered = add_packages(
        &guided,
        &["multirow", "booktabs", "amsmath", "titlesec", "parskip"],
        false,
    );
    assert_eq!(
        ordered.added,
        ["multirow", "booktabs", "amsmath", "titlesec", "parskip"]
    );
    assert_eq!(
        ordered
            .source
            .split('\n')
            .skip(5)
            .take(20)
            .collect::<Vec<_>>(),
        [
            "% Page",
            "\\usepackage[margin=25mm]{geometry}",
            "\\usepackage{parskip}",
            "\\usepackage[australian]{babel}",
            "\\usepackage{amsmath}",
            "",
            "% Figures and tables",
            "\\usepackage{graphicx}",
            "\\usepackage{booktabs}",
            "\\usepackage{siunitx}",
            "\\sisetup{per-mode = symbol}",
            "\\usepackage{multirow}",
            "",
            "% Links",
            "\\usepackage[hidelinks]{hyperref}",
            "\\hypersetup{pdflang = {en-AU}}",
            "\\usepackage{cleveref}",
            "\\usepackage{titlesec}",
            "",
            "\\begin{document}",
        ]
    );
    let out_of_order = lines(&[
        "\\documentclass{article}",
        "\\usepackage{hyperref}",
        "\\usepackage{graphicx}",
        "\\begin{document}",
        "\\end{document}",
    ]);
    let got = add_packages(&out_of_order, &["booktabs"], false).source;
    assert_eq!(got.split('\n').nth(3), Some("\\usepackage{booktabs}"));
    let got = add_packages(&out_of_order, &["amsmath"], false).source;
    assert_eq!(got.split('\n').nth(1), Some("\\usepackage{amsmath}"));
}

#[test]
fn odd_preambles() {
    let none = lines(&["\\section{A}", "Text"]);
    let edit = add_packages(&none, &["float"], false);
    assert!(edit.no_document && edit.added.is_empty() && edit.source == none);
    assert_eq!(
        add_packages("% \\begin{document}\n\\begin{document}", &["x"], false).source,
        "% \\begin{document}\n\\usepackage{x}\n\\begin{document}"
    );
    let one_liner =
        "\\documentclass{article}\\usepackage{amsmath}\\begin{document}\nHi\n\\end{document}";
    assert_eq!(
        add_packages(one_liner, &["float"], false).source,
        "\\documentclass{article}\\usepackage{amsmath}\n\\usepackage{float}\n\\begin{document}\nHi\n\\end{document}"
    );
    let shown = lines(&[
        "\\documentclass{article}",
        "\\begin{document}",
        "\\begin{verbatim}",
        "\\usepackage{float}",
        "\\end{verbatim}",
        "\\end{document}",
    ]);
    assert_eq!(add_packages(&shown, &["float"], false).added, ["float"]);
    // a document starting with a blank line before \begin{document} (2.8 looped here)
    assert_eq!(
        add_packages("\n\\begin{document}", &["x"], false).source,
        "\n\\usepackage{x}\n\\begin{document}"
    );
}

#[test]
fn first_packages_and_tikz_libraries() {
    let classy = lines(&[
        "\\documentclass[11pt,",
        "  a4paper]{article}",
        "\\usepackage{amsmath}",
        "\\usetikzlibrary{calc, arrows.meta}",
        "% \\usetikzlibrary{positioning}",
        "",
        "\\begin{document}",
        "\\end{document}",
    ]);
    let early = add_packages(&classy, &["standalone"], true);
    assert_eq!(
        early.source.split('\n').take(4).collect::<Vec<_>>(),
        [
            "\\documentclass[11pt,",
            "  a4paper]{article}",
            "\\usepackage{standalone}",
            "\\usepackage{amsmath}"
        ]
    );
    assert_eq!(
        add_packages(&early.source, &["standalone"], true).added,
        Vec::<String>::new()
    );
    let packed = add_packages(&early.source, &["circuitikz", "amsmath"], false);
    let libbed = add_libraries(
        &packed.source,
        &[
            "arrows.meta",
            "positioning",
            "shapes.geometric",
            "positioning",
        ],
    );
    assert_eq!(libbed.added, ["positioning", "shapes.geometric"]);
    assert_eq!(
        libbed.source,
        lines(&[
            "\\documentclass[11pt,",
            "  a4paper]{article}",
            "\\usepackage{standalone}",
            "\\usepackage{amsmath}",
            "\\usepackage{circuitikz}",
            "\\usetikzlibrary{calc, arrows.meta}",
            "\\usetikzlibrary{positioning,shapes.geometric}",
            "% \\usetikzlibrary{positioning}",
            "",
            "\\begin{document}",
            "\\end{document}",
        ])
    );
    let (range, insert) = change_between(&classy, &libbed.source);
    assert_eq!(
        format!("{}{insert}{}", &classy[..range.start], &classy[range.end..]),
        libbed.source
    );
    assert_eq!(change_between("abc", "abc"), (3..3, String::new()));
    assert_eq!(change_between("aXa", "aXXa"), (2..2, "X".into()));
    // never inside a character
    assert_eq!(change_between("é", "è"), (0..2, "è".into()));
}

#[test]
fn packages_in_files_the_preamble_inputs() {
    let files: HashSet<PathBuf> = [
        "paper/main.tex",
        "paper/preamble.tex",
        "chapters/one.tex",
        "paper/old.tex",
    ]
    .into_iter()
    .map(PathBuf::from)
    .collect();
    let read = |p: &Path| {
        Some(
            // the function joins with the platform's separator; compare as `/`
            match p.to_str()?.replace('\\', "/").as_str() {
                "paper/main.tex" => "\\input{preamble}\n\\include{chapters/one}\n% \\input{old}",
                "paper/preamble.tex" => "\\usepackage{float}",
                "chapters/one.tex" => "\\usepackage{booktabs}",
                "paper/old.tex" => "\\usepackage{tabularx}",
                _ => return None,
            }
            .to_owned(),
        )
    };
    let got: Vec<_> = preamble_inputs(Path::new("paper/main.tex"), &files, false, read)
        .into_iter()
        .collect();
    assert_eq!(got, ["booktabs", "float"]);
}

#[test]
fn typst_subfigure_definitions_go_after_the_preamble() {
    let doc = lines(&[
        "#set page(paper: \"a4\")",
        "#show heading: it => {",
        "  it",
        "}",
        "// Code",
        "#set raw(tab-size: 4)",
        "",
        "= Introduction",
        "Text.",
    ]);
    let added = add_typst_subfigure(&doc).unwrap();
    assert_eq!(
        added,
        lines(&[
            "#set page(paper: \"a4\")",
            "#show heading: it => {",
            "  it",
            "}",
            "// Code",
            "#set raw(tab-size: 4)",
            "",
            TYPST_SUBFIGURE,
            "= Introduction",
            "Text.",
        ])
    );
    assert_eq!(
        add_typst_subfigure("= Intro\n").unwrap(),
        format!("{TYPST_SUBFIGURE}\n= Intro\n")
    );
    assert_eq!(add_typst_subfigure(&added), None);
    assert_eq!(
        add_typst_subfigure("#import \"/style.typ\": *\n= Intro"),
        None
    );
    assert!(
        add_typst_subfigure("#import \"@preview/cetz:0.5.3\": *\n")
            .unwrap()
            .starts_with("#import \"@preview/cetz:0.5.3\": *\n\n#show")
    );
}

#[test]
fn figure_files_by_extension() {
    assert!(is_figure_file(Path::new("figures/a.PNG")));
    assert!(is_figure_file(Path::new("x.heic")));
    assert!(!is_figure_file(Path::new("main.tex")));
}
