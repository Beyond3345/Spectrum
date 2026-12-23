//! The preamble (2.8's `typstPreamble`, `typstDefinitions` and `pictureDocument`): the Typst
//! preamble of the house style for what the converted document uses.

use super::commented;
use super::context::{Ctx, Picture};
use super::facts::Facts;
use super::facts::theorem_function;
use super::re::{g, re, replace_first};
use crate::js::{json_string, number, to_fixed};

fn shown(text: Option<&String>) -> Option<&String> {
    text.filter(|t| !t.is_empty())
}

/// The page, text, paragraph and heading settings.
fn page_group(f: &Facts) -> Vec<String> {
    let report = f.report();
    let margin = f.margin.as_deref().unwrap_or("25mm");
    let paper = match f.paper {
        "a4" => "A4",
        "a5" => "A5",
        _ => "US Letter",
    };
    let margins = if margin.starts_with('(') {
        "the LaTeX margins".to_owned()
    } else {
        let spaced = replace_first(re!(r"(\d)([a-z]+)$"), margin, |m| {
            format!("{} {}", g(m, 1), g(m, 2))
        });
        format!("{spaced} margins all round")
    };
    let size = number(f.size);
    let language = f.language.map_or(String::new(), |(language, region)| {
        let region = if region.is_empty() {
            String::new()
        } else {
            format!(", region: \"{region}\"")
        };
        format!(", lang: \"{language}\"{region}")
    });
    let mut page = vec![
        "// Page".to_owned(),
        commented(
            &format!(
                "#set page(paper: {}, margin: {margin}, numbering: {})",
                json_string(f.paper),
                if f.page_numbers { "\"1\"" } else { "none" }
            ),
            &format!(
                "{paper}, {margins}{}",
                if f.page_numbers {
                    ", page numbers at the foot"
                } else {
                    ", no page numbers"
                }
            ),
        ),
        commented(
            &format!("#set text(size: {size}pt{language})"),
            &format!(
                "{size} pt text{}",
                match f.language {
                    Some((_, "AU")) => "; Australian English, and en-AU in the PDF",
                    Some(_) => "; the LaTeX's language",
                    None => "",
                }
            ),
        ),
        commented(
            "#set par(justify: true)",
            "straight right margins, as LaTeX sets them",
        ),
        if f.section_numbers {
            commented(
                "#set heading(numbering: \"1.1\")",
                if report {
                    "numbered chapters and sections: 1, 1.1, 1.1.1"
                } else {
                    "numbered headings: 1, 1.1, 1.1.1"
                },
            )
        } else {
            commented(
                "#set heading(numbering: none)",
                "headings without numbers, as the LaTeX had them",
            )
        },
    ];
    if report {
        page.push(commented(
            "#show heading.where(level: 1): set heading(supplement: [Chapter])",
            "references to a chapter read Chapter 2",
        ));
        page.push(commented(
            "#show heading.where(level: 1): it => pagebreak(weak: true) + it",
            "each chapter starts on a new page",
        ));
    }
    page
}

/// Equation numbering, the theorems' counter, and numbering by section or chapter.
fn maths_group(ctx: &Ctx) -> Vec<String> {
    let f = &ctx.facts;
    let report = f.report();
    let part = if report { "chapter" } else { "section" };
    let mut maths = Vec::new();
    if ctx.equations {
        maths.push(commented(
            "#set math.equation(numbering: \"(1)\")",
            "number display equations: (1), (2), ...",
        ));
    }
    if ctx.used.iter().any(|u| u.starts_with("theorem:")) {
        maths.push(commented(
            "#show figure.where(kind: \"theorem\"): it => align(start, it.body)",
            "a theorem draws its own heading, left aligned",
        ));
        maths.push(commented(
            "#show heading.where(level: 1): it => {",
            &format!("theorems count again in each {part}: 2.1, 2.2, ..."),
        ));
        maths.push("  counter(figure.where(kind: \"theorem\")).update(0)".to_owned());
        maths.push("  it".to_owned());
        maths.push("}".to_owned());
    }
    if !f.number_within.is_empty() || report {
        let what: Vec<String> = if f.number_within.is_empty() {
            ["equation", "figure", "table"].map(str::to_owned).to_vec()
        } else {
            f.number_within.clone()
        };
        let has = |name: &str| what.iter().any(|w| w == name);
        let floats = has("figure") || has("table");
        let plurals: Vec<String> = what.iter().map(|w| format!("{w}s")).collect();
        let list = replace_first(re!(r", ([^,]*)$"), &plurals.join(", "), |m| {
            format!(" and {}", g(m, 1))
        });
        maths.push(String::new());
        maths.push(format!(
            "// Number {list} by {part}: (2.1), Figure 2.1, ..."
        ));
        maths.push(commented(
            "#let by-section(pattern) = n => numbering(pattern, counter(heading).get().first(), n)",
            &format!("the {part} number, then the count"),
        ));
        if has("equation") && ctx.equations {
            maths.push(commented(
                "#set math.equation(numbering: by-section(\"(1.1)\"))",
                "equations: (2.1), (2.2), ...",
            ));
        }
        if floats {
            maths.push(commented(
                "#set figure(numbering: by-section(\"1.1\"))",
                "figures, tables and listings: 2.1, 2.2, ...",
            ));
        }
        maths.push(commented(
            "#show heading.where(level: 1): it => {",
            &format!("every {part} starts these counts again at 1"),
        ));
        if has("equation") {
            maths.push("  counter(math.equation).update(0)".to_owned());
        }
        if floats {
            for kind in ["image", "table", "raw"] {
                maths.push(format!("  counter(figure.where(kind: {kind})).update(0)"));
            }
        }
        maths.push("  it".to_owned());
        maths.push("}".to_owned());
    }
    maths
}

/// Captions above tables and algorithms, and the sub-figure's rules.
fn figures_group(ctx: &Ctx) -> Vec<String> {
    let mut figures = Vec::new();
    if ctx.tables {
        figures.push(commented(
            "#show figure.where(kind: table): set figure.caption(position: top)",
            "captions above tables, below figures",
        ));
        figures.push(commented(
            "#show table: set text(number-width: \"tabular\")",
            "digits of equal width, so numbers line up in columns",
        ));
    }
    if ctx.used.contains("algorithm") {
        figures.push(commented(
            "#show figure.where(kind: \"algorithm\"): set figure.caption(position: top)",
            "an algorithm's caption above it, as LaTeX's box puts it",
        ));
    }
    if ctx.used.contains("subfigure") {
        figures.push(commented(
            "#show figure.caption.where(kind: \"subfigure\"): it => [#context it.counter.display(it.numbering) #it.body]",
            "a panel's caption: (a) Measured output.",
        ));
        figures.push(commented(
            "#show figure: it => {",
            "each figure starts its panels again at (a)",
        ));
        figures.extend(
            [
                "  if it.kind != \"subfigure\" { counter(figure.where(kind: \"subfigure\")).update(0) }",
                "  it",
                "}",
            ]
            .map(str::to_owned),
        );
        figures.push(commented(
            "#show ref: it => {",
            "a reference to a panel reads Figure 1a",
        ));
        figures.extend(
            [
                "  let panel = it.element",
                "  if panel == none or panel.func() != figure or panel.kind != \"subfigure\" { return it }",
                "  let parent = query(figure.where(kind: image).before(panel.location())).last()",
                "  let number = parent.counter.display(parent.numbering, at: parent.location())",
                "  link(panel.location(), [Figure~#number#numbering(\"a\", ..panel.counter.at(panel.location()))])",
                "}",
            ]
            .map(str::to_owned),
        );
    }
    figures
}

/// The Typst preamble of the house style for what the converted document uses, its groups in the
/// house order.
pub(crate) fn typst_preamble(ctx: &Ctx) -> String {
    let mut groups: Vec<Vec<String>> = Vec::new();
    let title = shown(ctx.title_text.as_ref());
    let author = shown(ctx.author_plain.as_ref());
    if title.is_some() || author.is_some() {
        let mut document = vec![
            "// Document".to_owned(),
            commented(
                "#set document(",
                "the title and author, also shown in the PDF's properties",
            ),
        ];
        document.extend(title.map(|t| format!("  title: [{t}],")));
        document.extend(author.map(|a| format!("  author: {},", json_string(a))));
        document.push(")".to_owned());
        groups.push(document);
    }
    if ctx.has_bibliography {
        let title = ctx.bibliography_title.as_deref().unwrap_or("References");
        groups.push(vec![
            "// References".to_owned(),
            commented(
                &format!("#set bibliography(title: [{title}])"),
                if title == "References" {
                    "APA heads the list References, not Bibliography"
                } else {
                    "the title the LaTeX gave its bibliography"
                },
            ),
        ]);
    }
    groups.push(page_group(&ctx.facts));
    let maths = maths_group(ctx);
    if !maths.is_empty() {
        groups.push(
            std::iter::once("// Maths".to_owned())
                .chain(maths)
                .collect(),
        );
    }
    let figures = figures_group(ctx);
    if !figures.is_empty() {
        groups.push(
            std::iter::once("// Figures and tables".to_owned())
                .chain(figures)
                .collect(),
        );
    }
    if ctx.used.contains("code") {
        groups.push(vec![
            "// Code".to_owned(),
            commented("#set raw(tab-size: 4)", "a tab in code is four spaces wide"),
            commented(
                "#show raw.where(block: true): it => block(",
                "code in a light box, with line numbers down the left",
            ),
            "  width: 100%, fill: luma(249), stroke: 0.5pt + luma(204), inset: (x: 0.5em, y: 0.65em),".to_owned(),
            "  grid(columns: (auto, 1fr), column-gutter: 0.8em, row-gutter: 0.65em, align: (right, start),".to_owned(),
            "    ..it.lines.map(line => (text(fill: luma(128), size: 0.8em, str(line.number)), line)).flatten()),".to_owned(),
            ")".to_owned(),
            commented(
                "#show figure.where(kind: raw): set figure.caption(position: top)",
                "listing captions above the code",
            ),
            commented(
                "#show figure.where(kind: raw): set block(breakable: true)",
                "a long listing may run onto the next page",
            ),
        ]);
    }
    let groups: Vec<String> = groups.iter().map(|group| group.join("\n")).collect();
    groups.join("\n\n")
}

/// The house definitions the document uses: the sub-figure, the theorem set, the proof and the
/// solution.
pub(crate) fn typst_definitions(ctx: &Ctx) -> String {
    let mut lines: Vec<String> = Vec::new();
    if ctx.used.contains("subfigure") {
        lines.extend(
            [
                "// A panel of a figure: #subfigure(image(...), caption: [...]) <fig:name>, numbered (a), (b), ...",
                "#let subfigure = figure.with(kind: \"subfigure\", supplement: [Figure], numbering: \"(a)\")",
                "",
            ]
            .map(str::to_owned),
        );
    }
    let theorems: Vec<_> = ctx
        .facts
        .theorems
        .iter()
        .filter(|(name, _)| ctx.used.contains(&format!("theorem:{name}")))
        .collect();
    if !theorems.is_empty() {
        // the unnumbered ones print no number and take none
        let starred = theorems.iter().any(|(_, theorem)| theorem.starred);
        let (parameter, numbering, number) = if starred {
            (
                ", number: theorem-number",
                "number",
                "#name#if number != none [ #context counter(figure.where(kind: \"theorem\")).display(number)]",
            )
        } else {
            (
                "",
                "theorem-number",
                "#name #context counter(figure.where(kind: \"theorem\")).display(theorem-number)",
            )
        };
        lines.extend(
            [
                "// Theorem-like environments, all sharing one counter per section: Theorem 2.1, Example 2.2, ...",
                "#let theorem-number = n => numbering(\"1.1\", counter(heading).get().first(), n)",
                &format!("#let theorem-like(name, head-style: strong, body-style: body => body{parameter}) = (title: none, body) => figure("),
                &format!("  kind: \"theorem\", supplement: name, numbering: {numbering}, outlined: false,"),
                "  [",
                &format!("    #head-style[{number}#if title != none [ (#title)].]"),
                "    #body-style(body)",
                "  ],",
                ")",
            ]
            .map(str::to_owned),
        );
        for (name, theorem) in theorems {
            // the house theorem set's LaTeX styles: plain statements are italic, remarks have an
            // italic heading
            let style = match theorem.style.as_str() {
                "plain" => ", body-style: emph",
                "remark" => ", head-style: emph",
                _ => "",
            };
            let number = if theorem.starred {
                ", number: none"
            } else {
                ""
            };
            lines.push(format!(
                "#let {} = theorem-like([{}]{style}{number})",
                theorem_function(name),
                theorem.display
            ));
        }
    }
    if ctx.used.contains("proof") || ctx.used.contains("solution") {
        lines.push("#let proof(body, name: [Proof]) = block(width: 100%)[_#name._ #body #h(1fr) $square$] // ends with the proof box".to_owned());
    }
    if ctx.used.contains("solution") {
        lines.push("#let solution = proof.with(name: [Solution])".to_owned());
    }
    crate::js::trim(&lines.join("\n")).to_owned()
}

/// A picture as a document of its own, with what it needs from the main preamble, for the LaTeX
/// engine to compile to PDF.
pub(crate) fn picture_document(picture: &Picture, facts: &Facts) -> String {
    let width = format!(
        "\\setlength{{\\textwidth}}{{{}mm}}",
        // the document's line width, which a plot sized 0.8\textwidth reads
        to_fixed(facts.text_width_mm, 1)
    );
    let lines = [
        "\\documentclass[border=2pt]{standalone}",
        facts.picture_preamble.as_str(),
        facts.macros.as_str(),
        width.as_str(),
        "\\setlength{\\linewidth}{\\textwidth}",
        "\\begin{document}",
        picture.source.as_deref().unwrap_or(""),
        "\\end{document}",
    ];
    let lines: Vec<&str> = lines.into_iter().filter(|line| !line.is_empty()).collect();
    lines.join("\n")
}
