use super::*;

const BIBLATEX: &str = "\\documentclass{article}
\\usepackage[T1]{fontenc}
\\usepackage[backend=biber,style=apa,sorting=nyt]{biblatex}
\\DeclareLanguageMapping{english}{english-apa}
\\addbibresource{refs.bib}
% \\usepackage{natbib}
\\begin{document}
Text \\parencite{knuth}.
\\printbibliography
\\end{document}
";

const NATBIB: &str = "\\documentclass{article}
\\usepackage{amsmath}
\\usepackage[round]{natbib}
\\usepackage{cite}
\\begin{document}
Text \\citep{knuth}.
\\bibliographystyle{plainnat}
\\bibliography{refs,extra}
\\end{document}
";

const PLAIN: &str = "\\documentclass{article}
\\begin{document}
Text \\cite{knuth}.

\\bibliographystyle{plain}
\\bibliography{refs}
\\end{document}
";

const BARE: &str = "\\documentclass{article}
\\usepackage{graphicx}
\\begin{document}
Text \\cite{knuth}.
\\end{document}
";

const TYPST: &str = "#set page(paper: \"a4\")
= Intro
See @knuth. // see https://example.com/bibliography(x)
#bibliography(\"refs.bib\")
";

fn latex(text: &str, to: CitationStandard, biblatex: bool) -> String {
    switch_standard(text, DocLanguage::Latex, to, biblatex, &[])
        .map(|s| s.text)
        .unwrap_or_default()
}

/// The lines LaTeX reads (comment lines left out).
fn live(text: &str) -> String {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('%'))
        .collect::<Vec<_>>()
        .join("\n")
}

fn ways() -> Vec<(CitationStandard, bool)> {
    CitationStandard::ALL
        .into_iter()
        .flat_map(|s| [(s, true), (s, false)])
        .filter(|(s, b)| *b || s.bibtex_style().is_some())
        .collect()
}

/// Every standard to every other, from biblatex, natbib, plain BibTeX and no bibliography: the document is then
/// set up for the new one alone, the old one's code is gone, the `.bib` files and the text stay, and doing it
/// again changes nothing.
#[test]
fn every_standard_pair_rewrites_cleanly() {
    for fixture in [BIBLATEX, NATBIB, PLAIN, BARE] {
        let files = detect_setup(fixture, DocLanguage::Latex).bib_files;
        for (from, from_biblatex) in ways() {
            let start = latex(fixture, from, from_biblatex);
            assert_eq!(
                detect_setup(&start, DocLanguage::Latex).standard,
                Some(from),
                "{start}"
            );
            for (to, to_biblatex) in ways() {
                let out = latex(&start, to, to_biblatex);
                let why = format!("{from:?}/{from_biblatex} → {to:?}/{to_biblatex}:\n{out}");
                let setup = detect_setup(&out, DocLanguage::Latex);
                assert_eq!(setup.standard, Some(to), "{why}");
                assert_eq!(setup.biblatex, Some(to_biblatex), "{why}");
                if !files.is_empty() {
                    assert_eq!(setup.bib_files, files, "{why}");
                }
                assert_eq!(latex(&out, to, to_biblatex), out, "not settled: {why}");
                assert!(out.contains("Text \\"), "{why}");
                assert!(out.contains("\\end{document}"), "{why}");
                let read = live(&out);
                let count = |s: &str| read.matches(s).count();
                assert_eq!(count("{biblatex}") + count("{natbib}"), 1, "{why}");
                for stale in ["{cite}", "{apacite}", "-apa}"] {
                    assert_eq!(count(stale), 0, "{stale} left: {why}");
                }
                if to_biblatex {
                    assert_eq!(count("\\printbibliography"), 1, "{why}");
                    assert_eq!(count("\\bibliography{"), 0, "{why}");
                    assert_eq!(count("\\bibliographystyle"), 0, "{why}");
                    assert!(count("\\addbibresource") >= 1, "{why}");
                    assert!(
                        read.contains(&format!("style={},", to.biblatex_style()))
                            || read.contains(&format!("style={}]", to.biblatex_style())),
                        "{why}"
                    );
                } else {
                    assert_eq!(count("\\printbibliography"), 0, "{why}");
                    assert_eq!(count("\\addbibresource"), 0, "{why}");
                    assert_eq!(count("\\bibliography{"), 1, "{why}");
                    assert_eq!(
                        count(&format!(
                            "\\bibliographystyle{{{}}}",
                            to.bibtex_style().unwrap_or_default()
                        )),
                        1,
                        "{why}"
                    );
                    assert_eq!(count("\\bibliographystyle"), 1, "{why}");
                }
                // the body's citation commands are the author's: untouched
                let end = out.find("\\end{document}").unwrap_or(0);
                assert!(out[..end].contains("Text \\"), "{why}");
            }
        }
    }
}

#[test]
fn apa_to_ieee_rewrites_the_package_and_drops_the_stale_mapping() {
    let out = switch_standard(
        BIBLATEX,
        DocLanguage::Latex,
        CitationStandard::Ieee,
        true,
        &[],
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        out.text,
        "\\documentclass{article}
\\usepackage[T1]{fontenc}
\\usepackage[backend=biber,style=ieee,sorting=nyt]{biblatex}
\\addbibresource{refs.bib}
% \\usepackage{natbib}
\\begin{document}
Text \\parencite{knuth}.
\\printbibliography
\\end{document}
"
    );
    assert_eq!(
        out.summary,
        "Now IEEE with BibLaTeX (Biber), style=ieee. Took out \\DeclareLanguageMapping."
    );
    let again = switch_standard(
        &out.text,
        DocLanguage::Latex,
        CitationStandard::Ieee,
        true,
        &[],
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(again.text, out.text);
    assert!(again.summary.starts_with("Already IEEE"));
}

#[test]
fn natbib_to_biblatex_and_back() {
    let out = latex(NATBIB, CitationStandard::Harvard, true);
    assert_eq!(
        out,
        "\\documentclass{article}
\\usepackage{amsmath}
\\usepackage[backend=biber,style=authoryear,natbib=true]{biblatex}
\\addbibresource{refs.bib}
\\addbibresource{extra.bib}
\\begin{document}
Text \\citep{knuth}.
\\printbibliography
\\end{document}
"
    );
    let back = latex(&out, CitationStandard::Vancouver, false);
    assert_eq!(
        back,
        "\\documentclass{article}
\\usepackage{amsmath}
\\usepackage[numbers,sort&compress]{natbib}
\\begin{document}
Text \\citep{knuth}.
\\bibliographystyle{vancouver}
\\bibliography{refs,extra}
\\end{document}
"
    );
}

#[test]
fn plain_bibtex_gains_natbib_and_a_bare_document_gains_a_bibliography() {
    assert_eq!(
        latex(PLAIN, CitationStandard::Apa7, false),
        "\\documentclass{article}
\\usepackage[authoryear,round]{natbib}
\\begin{document}
Text \\cite{knuth}.

\\bibliographystyle{apalike}
\\bibliography{refs}
\\end{document}
"
    );
    let out = switch_standard(
        BARE,
        DocLanguage::Latex,
        CitationStandard::Apa7,
        true,
        &["sources.bib".into()],
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        out.text,
        "\\documentclass{article}
\\usepackage{graphicx}
\\usepackage[backend=biber,style=apa]{biblatex}
\\addbibresource{sources.bib}
\\begin{document}
Text \\cite{knuth}.
\\printbibliography
\\end{document}
"
    );
}

#[test]
fn mixed_package_lists_keep_their_other_packages() {
    let text = "\\documentclass{article}\n\\usepackage{amsmath,natbib,graphicx}\n\\begin{document}\nx\n\\bibliography{refs}\n\\end{document}\n";
    let out = latex(text, CitationStandard::Nature, true);
    assert!(out.contains("\\usepackage{amsmath,graphicx}\n"), "{out}");
    assert!(
        out.contains(
            "\\usepackage[backend=biber,style=nature]{biblatex}\n\\addbibresource{refs.bib}\n"
        ),
        "{out}"
    );
    let chicago = "\\documentclass{article}\n\\usepackage[authordate,backend=biber]{biblatex-chicago}\n\\addbibresource{r.bib}\n\\begin{document}\nx\n\\printbibliography\n\\end{document}\n";
    assert_eq!(
        detect_setup(chicago, DocLanguage::Latex).standard,
        Some(CitationStandard::Chicago)
    );
    let out = latex(chicago, CitationStandard::Mla, true);
    assert!(!out.contains("biblatex-chicago"), "{out}");
    assert!(out.contains("style=mla"), "{out}");
}

#[test]
fn mla_needs_biblatex() {
    let err = switch_standard(PLAIN, DocLanguage::Latex, CitationStandard::Mla, false, &[]);
    assert!(err.is_err_and(|e| e.to_string().contains("BibLaTeX")));
}

#[test]
fn typst_bibliography_takes_the_style() {
    assert_eq!(
        detect_setup(TYPST, DocLanguage::Typst).standard,
        Some(CitationStandard::Ieee),
        "Typst's default"
    );
    for to in CitationStandard::ALL {
        let out = switch_standard(TYPST, DocLanguage::Typst, to, true, &[])
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(
            out.text.contains(&format!(
                "#bibliography(\"refs.bib\", style: \"{}\")",
                to.typst_style()
            )),
            "{}",
            out.text
        );
        assert!(
            out.text
                .contains("// see https://example.com/bibliography(x)")
        );
        let setup = detect_setup(&out.text, DocLanguage::Typst);
        assert_eq!(
            (setup.standard, setup.bib_files.clone()),
            (Some(to), vec!["refs.bib".to_owned()])
        );
        for next in CitationStandard::ALL {
            let again = switch_standard(&out.text, DocLanguage::Typst, next, false, &[])
                .unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(
                detect_setup(&again.text, DocLanguage::Typst).standard,
                Some(next)
            );
            assert_eq!(again.text.matches("style:").count(), 1, "{}", again.text);
        }
    }
    let set_rule = "#set bibliography(style: \"apa\", title: [Works])\n#bibliography((\"a.bib\", \"b.bib\"))\n";
    let out = switch_standard(
        set_rule,
        DocLanguage::Typst,
        CitationStandard::Nature,
        true,
        &[],
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        out.text,
        "#set bibliography(style: \"nature\", title: [Works])\n#bibliography((\"a.bib\", \"b.bib\"))\n"
    );
    let none = switch_standard(
        "= Title\n",
        DocLanguage::Typst,
        CitationStandard::Acs,
        true,
        &["refs.bib".into()],
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        none.text,
        "= Title\n\n#bibliography(\"refs.bib\", style: \"american-chemical-society\")\n"
    );
}

#[test]
fn one_edit_covers_only_what_changed() {
    assert_eq!(one_edit("abcXYZdef", "abc12def"), (3..6, "12".to_owned()));
    assert_eq!(one_edit("same", "same"), (4..4, String::new()));
    assert_eq!(one_edit("a€b", "a€€b"), (4..4, "€".to_owned()));
}

/// references-05: natbib's commands need biblatex's `natbib=true`; biblatex's mean nothing to natbib.
#[test]
fn a_switch_leaves_no_citation_command_undefined() {
    let to_biblatex = live(&latex(NATBIB, CitationStandard::Apa7, true));
    assert!(to_biblatex.contains("{biblatex}"), "{to_biblatex}");
    assert!(
        !to_biblatex.contains("\\citep") || to_biblatex.contains("natbib"),
        "\\citep is undefined:\n{to_biblatex}"
    );
}

/// references-05, the other way.
#[test]
fn a_switch_to_bibtex_leaves_no_biblatex_command() {
    let to_natbib = live(&latex(BIBLATEX, CitationStandard::Apa7, false));
    assert!(to_natbib.contains("\\bibliographystyle"), "{to_natbib}");
    assert!(
        !to_natbib.contains("\\parencite"),
        "\\parencite is undefined:\n{to_natbib}"
    );
}

#[test]
fn citation_commands_follow_the_package() {
    let text = "\\documentclass{article}
\\usepackage[style=apa]{biblatex}
\\newcommand{\\parencite}{x}
\\addbibresource{r.bib}
\\begin{document}
\\Textcite{a} and \\parencite[see][p.~2]{b}, \\autocite*{c}. % \\textcite{d}
\\footcite{e} \\parencites{f}{g} \\cite{h}
\\printbibliography
\\end{document}
";
    let done = switch_standard(text, DocLanguage::Latex, CitationStandard::Ieee, false, &[])
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        done.text.contains(
            "\\Citet{a} and \\citep[see][p.~2]{b}, \\citeyearpar{c}. % \\textcite{d}\n\\footcite{e} \\parencites{f}{g} \\cite{h}\n"
        ),
        "{}",
        done.text
    );
    assert!(done.text.contains("\\newcommand{\\parencite}{x}"));
    assert!(
        done.summary
            .ends_with("natbib has no \\parencites, \\footcite: change them by hand."),
        "{}",
        done.summary
    );

    // chapters' commands aren't seen: natbib's keep working, biblatex's are named
    let chapters = NATBIB.replace(
        "Text \\citep{knuth}.",
        "\\setcitestyle{square}\n\\input{one}",
    );
    let out = latex(&chapters, CitationStandard::Apa7, true);
    assert!(
        out.contains("natbib=true") && !out.contains("\\setcitestyle"),
        "{out}"
    );
    let back = switch_standard(
        &BIBLATEX.replace("Text", "\\include{one}"),
        DocLanguage::Latex,
        CitationStandard::Apa7,
        false,
        &[],
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert!(back.summary.contains("In the files it includes"));
}
