//! 2.8's `convert.test.js`, the Typst pre-pass's cases.

use super::state::{Block, Ctx, Kind};
use super::{prepare_typst, re, typst_facts};
use crate::floats::TablePartRule;

fn ctx(labels: &[&str], keys: &[&str]) -> Ctx {
    Ctx {
        facts: typst_facts(),
        main: "main.typ".to_owned(),
        labels: labels.iter().map(|l| (*l).to_owned()).collect(),
        bib_keys: keys.iter().map(|k| (*k).to_owned()).collect(),
        ..Ctx::default()
    }
}

fn kind_of(block: &Block) -> String {
    match block.kind {
        Kind::Picture { inline: true, .. } => "picture inline".to_owned(),
        _ => block.kind.name().to_owned(),
    }
}

// 'the Typst pre-pass reads semicolons, a #text over lines, short rules, the document's own
// functions and packages'
#[test]
fn the_pre_pass_reads_semicolons_a_text_over_lines_short_rules_own_functions_and_packages() {
    let mut ctx = ctx(&["sec:a"], &["Masters2013"]);
    let source = [
        "#import \"@preview/spectrum-sketch:0.1.0\": sketch",
        "#set text(size: 10pt); #set heading(numbering: none)",
        "#let rated(value) = [rated at #value]",
        "#let stars(n) = for i in range(n) [★]",
        "#let boxed(body) = { set text(weight: \"bold\"); box(body) }",
        "#let steps(..items) = enum(numbering: \"Step 1.\", ..items)",
        "#align(center)[",
        "  #title()",
        "  #text(size: 12pt)[Your Name \\",
        "    School of Engineering]",
        "]",
        "= One <sec:a>",
        "#let speed = [13~V/µs]; The slew rate is #speed, #rated[4.7~kΩ], as @sec:a and @Masters2013[p.~45] say. #stars(3) #boxed[Kept, @sec:a.]",
        "",
        "#sketch[A drawing]",
        "",
        "#steps[First][Second]",
        "",
        "#table(columns: 3, stroke: none, [a], [b], [c], table.hline(start: 1, end: 3), [d], [e], [f], table.hline(start: 2, end: none), [g], [h], [i])",
    ]
    .join("\n");
    let prepared = prepare_typst(&source, &mut ctx, "main.typ");
    let (input, state) = (&prepared.input, &prepared.state);
    assert!(
        (ctx.facts.size - 10.0).abs() < f64::EPSILON && !ctx.facts.heading_numbers,
        "both rules of a line"
    );
    assert!(
        re(r"The slew rate is SPXI\d+X, rated at SPXI\d+X, as SPXI\d+X say\. SPXB\d+X Kept, SPXI\d+X\.")
            .is_match(input),
        "{input}"
    );
    assert_eq!(
        state.inlines,
        [
            "\\qty{13}{\\volt\\per\\micro\\second}",
            "\\qty{4.7}{\\kilo\\ohm}",
            "\\cref{sec:a} and \\parencite[p.~45]{Masters2013}",
            "\\cref{sec:a}"
        ]
    );
    assert_eq!(
        state.blocks.iter().map(kind_of).collect::<Vec<_>>(),
        ["maketitle", "heading", "picture inline", "picture", "table"]
    );
    assert!(
        re(r#"#enum\(numbering: "Step 1\.", \[First\], \[Second\]\)"#).is_match(input),
        "a sink passes its arguments on: {input}"
    );
    let Kind::Maketitle { lines } = &state.blocks[0].kind else {
        panic!("the title block");
    };
    assert!(
        re(r"^#text\(size: 12pt\)\[Your Name \\\s+School of Engineering\]$")
            .is_match(&state.pieces[lines[0]]),
        "the #text over two lines is one line of the title block: {}",
        state.pieces[lines[0]]
    );
    let pictures: Vec<(&str, &str)> = ctx
        .pictures
        .iter()
        .map(|p| {
            (
                p.body.as_deref().unwrap_or(""),
                p.what.as_deref().unwrap_or(""),
            )
        })
        .collect();
    assert_eq!(
        pictures,
        [
            (
                "stars(3)",
                "the output of the document’s own function stars"
            ),
            (
                "sketch[A drawing]",
                "a drawing made with @preview/spectrum-sketch:0.1.0"
            )
        ]
    );
    let Kind::Table(table) = &state.blocks[4].kind else {
        panic!("the table");
    };
    assert_eq!(
        table.model.part_rules,
        [
            TablePartRule {
                row: 0,
                from: 1,
                to: 2
            },
            TablePartRule {
                row: 1,
                from: 2,
                to: 2
            }
        ]
    );
    let notes: Vec<&str> = ctx.notes.iter().map(|n| n.text.as_str()).collect();
    assert!(
        notes.join("\n").contains(
            "function boxed does more than Spectrum can write in LaTeX, so only the text given to it was kept"
        ),
        "{notes:?}"
    );
}

// 'the Typst pre-pass keeps comments in their places, and reads the house \Call in a sentence
// and in maths'
#[test]
fn the_pre_pass_keeps_comments_in_their_places_and_reads_the_house_call() {
    let mut ctx = ctx(&[], &[]);
    let source = [
        "#set text(lang: \"en\")",
        "",
        "// before the body",
        "#set page(numbering: none)",
        "",
        "#figure(",
        "  // inside the figure",
        "  rect(width: 10mm),",
        "  caption: [A box.],",
        ")",
        "",
        "One line",
        "// inside a paragraph",
        "and #smallcaps[Relax]; ($u$, $v$) or $x <- #smallcaps[Min];(Q)$.",
    ]
    .join("\n");
    let prepared = prepare_typst(&source, &mut ctx, "main.typ");
    let (input, state) = (&prepared.input, &prepared.state);
    let blocks: Vec<(&str, Option<&str>)> = state
        .blocks
        .iter()
        .map(|b| {
            let detail = match &b.kind {
                Kind::Raw { latex } => Some(latex.as_str()),
                Kind::Numbering { style } => style.as_deref(),
                _ => None,
            };
            (b.kind.name(), detail)
        })
        .collect();
    assert_eq!(
        blocks,
        [
            ("raw", Some("% before the body")),
            ("numbering", None),
            ("raw", Some("% inside the figure")),
            ("figure", None)
        ]
    );
    assert!(
        re(r#"One line\nSPXC0X\nand SPXI0X\$u\$, \$v\$SPXI1X or \$x <- "SPXI2X"Q"SPXI3X"\$\."#)
            .is_match(input),
        "{input}"
    );
    assert_eq!(state.comments, ["% inside a paragraph"]);
    assert_eq!(state.inlines, ["\\Call{Relax}{", "}", "\\Call{Min}{", "}"]);
}
