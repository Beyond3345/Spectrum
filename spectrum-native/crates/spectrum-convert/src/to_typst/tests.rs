//! 2.8's `convert.test.js`: the maths rules Spectrum adds to tex2typst, what the pre-pass holds,
//! and mhchem's formulas.

use super::chemistry::chemistry_typst;
use super::context::Ctx;
use super::facts::latex_facts;
use super::maths::typst_maths;
use super::prepare::prepare_latex;
use super::re::{re, test};
use super::state::{BlockKind, Layout};
use super::{Labels, typst_colour};

#[test]
fn the_maths_rules_spectrum_adds_to_tex2typst() {
    assert_eq!(
        typst_maths("p(\\lambda) \\coloneqq \\det(A)").as_deref(),
        Some("p(lambda) := det(A)")
    );
    assert_eq!(
        typst_maths("R_\\mathrm{in} + v_\\mathrm{d} + A_{\\mathrm{v}}").as_deref(),
        Some("R_\"in\" + v_\"d\" + A_\"v\"")
    );
    assert_eq!(
        typst_maths("\\mathop{\\mathrm{tr}} A").as_deref(),
        Some("op(\"tr\") A")
    );
    assert_eq!(
        typst_maths("A \\xrightarrow{f} B").as_deref(),
        Some("A limits(-->)^f B")
    );
    assert_eq!(
        typst_maths("\\left\\lVert x \\right\\rVert").as_deref(),
        Some("norm(x)")
    );
    assert_eq!(
        typst_maths("\\begin{gathered} a \\\\ b \\end{gathered}"),
        None,
        "pandoc writes what tex2typst can’t"
    );
}

#[test]
fn the_pre_pass_holds_each_house_construct_for_pandoc_with_units_in_maths_as_text() {
    let source = [
        "\\documentclass[11pt,a4paper]{article}",
        "\\usepackage[margin=25mm]{geometry}\\usepackage[australian]{babel}\\usepackage{tikz}",
        "\\newtheorem{theorem}{Theorem}[section]",
        "\\begin{document}",
        "A resistor of \\qty{4.7}{\\kilo\\ohm}, and $f = \\qty{1}{\\hertz}$.",
        "",
        "% a comment between paragraphs",
        "",
        "\\begin{figure}[ht]\\centering\\begin{tikzpicture}\\draw (0,0) -- (1,1);\\end{tikzpicture}\\caption{A line.}\\label{fig:line}\\end{figure}",
        "\\begin{theorem}[Euclid]\\label{thm:e} Primes. \\end{theorem}",
        "\\end{document}",
    ]
    .join("\n");
    let facts = latex_facts(&source[..source.find("\\begin{document}").unwrap()]);
    assert_eq!(facts.klass, "article");
    assert!((facts.size - 11.0).abs() < f64::EPSILON);
    assert_eq!(facts.paper, "a4");
    assert_eq!(facts.margin.as_deref(), Some("25mm"));
    assert_eq!(facts.language, Some(("en", "AU")));
    let mut ctx = Ctx::new(facts);
    ctx.labels = Labels::new(&["fig:line".to_owned(), "thm:e".to_owned()], &ctx.bib_keys);
    let prepared = prepare_latex(&source, &mut ctx, "main.tex", true);
    let (input, state) = (prepared.input, prepared.state);
    assert!(
        test(
            re!(r"A resistor of SPXI\d+X, and \$f = \\text\{SPXI\d+X\}\$"),
            &input
        ),
        "{input}"
    );
    let maths: Vec<&str> = state.inlines[..2]
        .iter()
        .map(|i| i.maths.as_str())
        .collect();
    assert_eq!(maths, ["4.7 thin \"kΩ\"", "1 thin \"Hz\""]);
    let kinds: Vec<&str> = state.blocks.iter().map(BlockKind::name).collect();
    assert_eq!(kinds, ["raw", "figure", "theorem"]);
    assert_eq!(
        state.blocks[0],
        BlockKind::Raw("// a comment between paragraphs".to_owned())
    );
    assert_eq!(
        ctx.pictures.len(),
        1,
        "the drawing is held to compile on its own"
    );
    let BlockKind::Figure(figure) = &state.blocks[1] else {
        panic!("a figure");
    };
    assert!(matches!(figure.layout, Layout::Single(_)));
    assert_eq!(figure.label.as_deref(), Some("fig:line"));
    let BlockKind::Theorem(theorem) = &state.blocks[2] else {
        panic!("a theorem");
    };
    assert_eq!(theorem.label.as_deref(), Some("thm:e"));
    assert!(!test(re!(r"tikzpicture|\\begin\{figure\}"), &input));
    assert!(
        test(
            re!(r"\\begin\{spxpiece\d+\}\nEuclid\n\\end\{spxpiece\d+\}"),
            &input
        ),
        "the theorem’s title is a piece for pandoc"
    );
}

#[test]
fn mhchem_formulas_become_typst_text_subscripts_charges_and_arrows_upright() {
    assert_eq!(
        chemistry_typst("NO3-").as_deref(),
        Some("NO#sub[3]#super[−]")
    );
    assert_eq!(
        chemistry_typst("PO4^3-").as_deref(),
        Some("PO#sub[4]#super[3−]")
    );
    assert_eq!(
        chemistry_typst("2H2 + O2 -> 2H2O").as_deref(),
        Some("2H#sub[2] + O#sub[2] → 2H#sub[2]O")
    );
    assert_eq!(
        chemistry_typst("Ca(OH)2 <=> Ca^{2+}").as_deref(),
        Some("Ca(OH)#sub[2] ⇌ Ca#super[2+]")
    );
    assert_eq!(
        chemistry_typst("\\alpha"),
        None,
        "a formula with a command keeps its text another way"
    );
}

#[test]
fn a_size_after_centering_is_read() {
    let source = "\\begin{document}\\begin{table}\\centering\\small\\begin{tabular}{l}a\\end{tabular}\nSource\\end{table}\\end{document}";
    let input = prepare_latex(source, &mut Ctx::default(), "main.tex", true).input;
    assert!(
        !input.contains("centering") && input.contains("Source"),
        "{input}"
    );
}

#[test]
fn labels_keep_letters_of_any_script_and_stay_apart() {
    let labels: Vec<String> = ["sec:引言", "eq:a/b", "eq:a+b", "eq:a-b", "smith", "a b."]
        .map(str::to_owned)
        .to_vec();
    let names = Labels::new(&labels, &std::iter::once("smith".to_owned()).collect());
    assert_eq!(
        names.names(),
        [
            "sec:引言",
            "eq:a-b-2",
            "eq:a-b-3",
            "eq:a-b",
            "smith-2",
            "a-b."
        ]
    );
    assert_eq!(names.typst(" eq:a/b "), "eq:a-b-2");
}

#[test]
fn xcolor_colours_as_typst_writes_them() {
    assert_eq!(
        typst_colour("yellow!30", None, &[]).as_deref(),
        Some("rgb(\"#ffff00\").lighten(70%)")
    );
    assert_eq!(
        typst_colour("0.2,0.4,0.6", Some("rgb"), &[]).as_deref(),
        Some("rgb(20%, 40%, 60%)")
    );
    assert_eq!(
        typst_colour("gray!50!black", None, &[]).as_deref(),
        Some("rgb(\"#808080\").darken(50%)")
    );
    assert_eq!(typst_colour("mystery", None, &[]), None);
}
