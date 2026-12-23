//! The LaTeX preamble of the house style for what the converted document uses, its groups in the
//! house order.

use std::sync::LazyLock;

use regex::Regex;

use super::jsre::re;
mod languages;
mod pictures;

pub(crate) use languages::{Cjk, cjk_in};
pub(crate) use languages::{Letters, letters_in, no_code_letter};
use languages::{
    apa_words, babel, chinese_words, cjk_lines, cleveref_option, code_letters, font_lines,
    reference_words,
};
use pictures::{loads, picture_lines};

use super::facts::{Facts, latex_paper};
use super::state::{Ctx, TexSource};
use crate::js::{number, round, trim};
use crate::latex_read::escape_tex_text;

const COL: usize = 40;

/// A preamble line with its comment in column 41, or one space after a line too long for that.
pub(super) fn commented(code: &str, comment: &str) -> String {
    let width = code.encode_utf16().count();
    if width < COL {
        format!("{code}{}% {comment}", " ".repeat(COL - width))
    } else {
        format!("{code} % {comment}")
    }
}

static STARTS_DIGIT: LazyLock<Regex> = LazyLock::new(|| re(r"^\d"));
static MARGIN_SIDE: LazyLock<Regex> = LazyLock::new(|| re(r"(\w+):\s*([\d.]+\w+)"));
static ONLY_25MM: LazyLock<Regex> = LazyLock::new(|| re(r"^margin=25mm$"));
/// Each side a Typst margin names, and geometry's option for it, the wider ones first.
const SIDES: [(&str, &str); 9] = [
    ("rest", "margin"),
    ("x", "hmargin"),
    ("y", "vmargin"),
    ("left", "left"),
    ("right", "right"),
    ("inside", "twoside,inner"),
    ("outside", "twoside,outer"),
    ("top", "top"),
    ("bottom", "bottom"),
];

/// The page's margins as geometry's options.
fn geometry(margin: Option<&str>) -> String {
    let margin = margin.filter(|m| !m.is_empty()).unwrap_or("25mm");
    if STARTS_DIGIT.is_match(margin) {
        return format!("margin={margin}");
    }
    let given = |side: &str| {
        MARGIN_SIDE
            .captures_iter(margin)
            .find(|m| &m[1] == side)
            .map(|m| m[2].to_owned())
    };
    let sides: Vec<String> = SIDES
        .iter()
        .filter_map(|(side, option)| Some(format!("{option}={}", given(side)?)))
        .collect();
    let has = |names: &[&str]| names.iter().any(|n| given(n).is_some());
    let across = has(&["x"]) || (has(&["left", "inside"]) && has(&["right", "outside"]));
    let down = has(&["y"]) || (has(&["top"]) && has(&["bottom"]));
    if has(&["rest"]) || (across && down) {
        sides.join(",")
    } else {
        // the sides it leaves out keep the house margin
        let mut all = vec!["margin=25mm".to_owned()];
        all.extend(sides);
        all.join(",")
    }
}

const LISTINGS_STYLE: [&str; 24] = [
    "",
    "% How code looks: set language=... per listing (Python, C, Java, Matlab, bash, SQL, ...).",
    "% Under pdfLaTeX listings only reads plain ASCII, so keep accents and emoji out of code.",
    "\\lstdefinestyle{report}{",
    "  basicstyle       = \\ttfamily\\small,",
    "  keywordstyle     = \\color{blue!70!black}\\bfseries,",
    "  commentstyle     = \\color{green!40!black}\\itshape,",
    "  stringstyle      = \\color{red!60!black},",
    "  numbers          = left,              % line numbers down the left",
    "  numberstyle      = \\tiny\\color{gray},",
    "  frame            = single,",
    "  rulecolor        = \\color{gray!40},",
    "  backgroundcolor  = \\color{gray!5},",
    "  breaklines       = true,              % wrap long lines instead of running off the page",
    "  postbreak        = \\mbox{\\textcolor{gray}{$\\hookrightarrow$}\\space},",
    "  columns          = fullflexible,      % natural letter spacing, not fixed-width columns",
    "  keepspaces       = true,",
    "  showstringspaces = false,",
    "  upquote          = true,              % straight quotes, as typed",
    "  tabsize          = 4,",
    "  xleftmargin      = 1.5em,             % room for the line numbers",
    "  framexleftmargin = 0.5em",
    "}",
    "\\lstset{style=report}",
];

/// The class line and what a picture's own document needs.
fn class_group(ctx: &Ctx, pictures: &[&TexSource], paper: &str) -> Vec<String> {
    let f = &ctx.facts;
    let size = number(round(f.size));
    let options = ctx.source_class.as_ref().map_or_else(
        || {
            let mut options = vec![format!("{size}pt"), paper.to_owned()];
            options.extend(f.landscape.then(|| "landscape".to_owned()));
            options.extend(f.two_columns.then(|| "twocolumn".to_owned()));
            options
        },
        |c| c.options.clone(),
    );
    let class = ctx
        .source_class
        .as_ref()
        .map_or(if f.report { "report" } else { "article" }, |c| &c.name);
    let options = if options.is_empty() {
        String::new()
    } else {
        format!("[{}]", options.join(","))
    };
    let sheet = paper
        .replacen("paper", "", 1)
        .to_uppercase()
        .replacen("LETTER", "US Letter", 1);
    let sheet = if f.landscape {
        format!("{sheet} landscape")
    } else {
        sheet
    };
    let mut group = vec![commented(
        &format!("\\documentclass{options}{{{class}}}"),
        &format!(
            "{size} pt text on {sheet} paper{}",
            if f.report {
                "; chapters and a title page"
            } else {
                ""
            }
        ),
    )];
    if pictures
        .iter()
        .any(|p| p.standalone.as_deref().is_some_and(|s| !s.is_empty()))
    {
        group.push(commented(
            "\\usepackage{standalone}",
            "\\includestandalone, for the diagram composer's drawings",
        ));
    }
    group
}

/// The head and the foot of every page, a chapter's first and the title's too, as Typst has them.
fn page_edges(ctx: &Ctx) -> Vec<String> {
    let mut lines = vec![
        commented(
            "\\usepackage{fancyhdr}",
            "text at the head and the foot of every page",
        ),
        "\\pagestyle{fancy}".to_owned(),
        "\\fancyhf{}".to_owned(),
        "\\renewcommand{\\headrulewidth}{0pt}".to_owned(),
    ];
    if let Some((side, header)) = &ctx.header_latex {
        lines.push(format!("\\fancyhead[{side}]{{{header}}}"));
    }
    match &ctx.footer_latex {
        Some((side, footer)) => lines.push(format!("\\fancyfoot[{side}]{{{footer}}}")),
        None if ctx.facts.numbering.is_some() => {
            lines.push("\\fancyfoot[C]{\\thepage}".to_owned());
        }
        None => {}
    }
    lines.push("\\makeatletter\\let\\ps@plain\\ps@fancy\\makeatother".to_owned());
    lines
}

/// The page group: geometry, the language and the fonts.
fn page_group(ctx: &Ctx, lang: &str) -> Vec<String> {
    let f = &ctx.facts;
    let used = &ctx.used;
    let mut geometry = geometry(f.margin.as_deref());
    for option in &f.sheet {
        geometry = format!("{geometry},{option}");
    }
    let mut group = vec![
        "% Page".to_owned(),
        commented(
            &format!("\\usepackage[{geometry}]{{geometry}}"),
            if ONLY_25MM.is_match(&geometry) {
                "25 mm margins all round"
            } else {
                "the Typst page's margins"
            },
        ),
        commented(
            "\\usepackage{parskip}",
            "a blank line between paragraphs instead of an indent",
        ),
        commented(
            &format!("\\usepackage[{lang}]{{babel}}"),
            if lang == "australian" {
                "Australian hyphenation, and \\today as 17 October 2026"
            } else {
                "the document's language"
            },
        ),
        commented(
            "\\usepackage{microtype}",
            "small spacing tweaks so lines break more evenly",
        ),
    ];
    // before microtype, which looks at the fonts; babel wants a Cyrillic font there already
    let at = group.len() - 1 - usize::from(ctx.letters.cyrillic);
    group.splice(at..at, font_lines(&ctx.letters, lang));
    if let Some(cjk) = ctx.cjk {
        // before microtype, which looks at the fonts
        let at = group.len() - 1;
        group.splice(at..at, cjk_lines(cjk));
    }
    if used.has("soul") {
        group.push(commented(
            "\\usepackage{soul}",
            "underlined, struck out and highlighted text: \\ul, \\st and \\hl",
        ));
        if !used.has("code") {
            group.push(commented(
                "\\usepackage{xcolor}",
                "the colour \\hl highlights in",
            ));
        }
    }
    if ctx.header_latex.is_some() || ctx.footer_latex.is_some() {
        group.extend(page_edges(ctx));
    } else if f.numbering.is_none() && !f.report {
        group.push(commented(
            "\\pagestyle{empty}",
            "no page numbers, as the Typst had none",
        ));
    }
    group
}

/// The figures and tables group: each package something uses, then the pictures' own lines.
fn figures_group(ctx: &Ctx, pictures: &[&TexSource]) -> Vec<String> {
    let used = &ctx.used;
    let packages = [
        ("graphicx", "\\includegraphics, for photos and saved plots"),
        ("float", "figures and tables kept in their column: [H]"),
        (
            "subcaption",
            "sub-figures (a), (b), each with its own caption and label",
        ),
        (
            "booktabs",
            "\\toprule, \\midrule and \\bottomrule for clean tables",
        ),
        (
            "tabularx",
            "tables that stretch to the line, with wrapping X columns",
        ),
        (
            "xltabular",
            "long tables that break across pages, with X columns",
        ),
        ("siunitx", ""),
        ("multirow", "cells merged down the rows"),
        ("makecell", "a line break inside a cell"),
        ("threeparttable", "notes under a table"),
    ];
    let mut group = Vec::new();
    for (package, comment) in packages {
        if package == "siunitx" {
            if used.has("siunitx") || ctx.units {
                group.push(commented(
                    "\\usepackage{siunitx}",
                    "numbers and units: \\qty{6.6}{\\kilo\\watt}, aligned table columns",
                ));
                group.push("\\sisetup{group-separator={,},group-minimum-digits=4,group-digits=integer,per-mode=symbol} % 7,790 with a comma, 0.3574 left whole, and V/µs".to_owned());
            }
        } else if used.has(package) {
            group.push(commented(&format!("\\usepackage{{{package}}}"), comment));
        }
    }
    group.extend(picture_lines(pictures, used));
    group
}

/// The code group: listings and its look, and the pseudocode packages.
fn code_group(ctx: &Ctx) -> Vec<String> {
    let used = &ctx.used;
    let mut group = Vec::new();
    if used.has("code") {
        group.push(commented(
            "\\usepackage{xcolor}",
            "named colours for the code highlighting below",
        ));
        group.push(commented(
            "\\usepackage{listings}",
            "highlighted code blocks and \\lstinline, with no shell-escape",
        ));
    }
    if used.has("algorithm") {
        group.push(commented(
            "\\usepackage{algorithm}",
            "numbered, captioned boxes for algorithms",
        ));
        group.push(commented(
            "\\usepackage{algpseudocode}",
            "pseudocode commands: \\State, \\If, \\While, \\Function, ...",
        ));
        group.push("\\algrenewcommand\\algorithmicrequire{\\textbf{Input:}}    % \\Require prints Input: rather than Require:".to_owned());
        group.push("\\algrenewcommand\\algorithmicensure{\\textbf{Output:}}    % \\Ensure prints Output: rather than Ensure:".to_owned());
    }
    if used.has("code") {
        group.extend(LISTINGS_STYLE.iter().map(|l| (*l).to_owned()));
        group.extend(code_letters(&ctx.letters));
    }
    group
}

/// The numbering and the theorem-like environments the document sets up itself.
fn own_lines(ctx: &Ctx) -> Vec<String> {
    let f = &ctx.facts;
    let used = &ctx.used;
    let unit = if f.report { "chapter" } else { "section" };
    let mut own = Vec::new();
    if f.by_section && !f.report {
        own.push(
            "% Number equations, figures and tables by section: (2.1), Figure 2.1, ...".to_owned(),
        );
        for counter in ["equation", "figure", "table"] {
            own.push(format!("\\numberwithin{{{counter}}}{{{unit}}}"));
        }
    }
    if !f.heading_numbers {
        own.push(commented(
            "\\setcounter{secnumdepth}{0}",
            "headings without numbers, as the Typst had them",
        ));
    }
    let theorems: Vec<_> = f
        .theorems
        .iter()
        .filter(|(name, _)| used.has(&format!("theorem:{name}")))
        .collect();
    if !theorems.is_empty() || used.has("solution") {
        own.push(String::new());
        own.push(format!(
            "% Theorem-like environments, all sharing one counter per {unit}: Theorem 2.1, Example 2.2, ..."
        ));
        let mut first: Option<&str> = None;
        let mut style = None;
        for (name, theorem) in theorems {
            if style != Some(theorem.style) {
                style = Some(theorem.style);
                own.push(format!("\\theoremstyle{{{}}}", theorem.style));
            }
            let display = &theorem.display;
            if !theorem.numbered {
                own.push(format!("\\newtheorem*{{{name}}}{{{display}}}"));
                continue;
            }
            own.push(match first {
                Some(first) => format!("\\newtheorem{{{name}}}[{first}]{{{display}}}"),
                None => format!("\\newtheorem{{{name}}}{{{display}}}[{unit}]"),
            });
            first.get_or_insert(name);
        }
        if used.has("solution") {
            own.push(
                "\\newenvironment{solution}{\\begin{proof}[Solution]}{\\end{proof}}".to_owned(),
            );
        }
    }
    own
}

/// The references group: biblatex with Biber, in the bibliography's style.
fn references_group(ctx: &Ctx, lang: &str) -> Vec<String> {
    let style = &ctx.bib_style;
    let mut group = vec![
        "% References".to_owned(),
        commented(
            "\\usepackage{csquotes}",
            "quotation marks that follow the document's language",
        ),
        format!(
            "\\usepackage[backend=biber,style={style},natbib=true]{{biblatex}} % {}; compile with Biber",
            if style == "apa" { "APA 7" } else { style }
        ),
    ];
    if let Some(words) = apa_words(lang).filter(|_| style == "apa") {
        group.push(format!("\\DeclareLanguageMapping{{{lang}}}{{{words}-apa}}"));
    }
    group.push(commented(
        "\\usepackage{xurl}",
        "allow long bibliography URLs to wrap within the page",
    ));
    group.push(format!("\\addbibresource{{{}}}", ctx.bib_file));
    group
}

/// The maths group: amsmath, and mathtools and amsthm when something uses them.
fn maths_group(ctx: &Ctx) -> Vec<String> {
    let used = &ctx.used;
    let mut maths = vec![
        "% Maths".to_owned(),
        commented(
            "\\usepackage{amsmath}",
            "align, cases, matrices and \\text inside maths",
        ),
        commented("\\usepackage{amssymb}", "extra symbols such as \\mathbb{R}"),
    ];
    if used.has("mathtools") {
        maths.push(commented(
            "\\usepackage{mathtools}",
            "fixes and extras for amsmath, such as \\coloneqq",
        ));
    }
    let any_theorem = ctx
        .facts
        .theorems
        .iter()
        .any(|(name, _)| used.has(&format!("theorem:{name}")));
    if any_theorem || used.has("proof") || used.has("solution") {
        maths.push(commented(
            "\\usepackage{amsthm}",
            "theorem, definition and proof environments",
        ));
    }
    maths
}

/// babel's name for the document's language, or `None` when the house preamble has none for it.
pub(crate) fn babel_of(facts: &Facts) -> Option<&'static str> {
    babel(&facts.language()).or_else(|| babel(&facts.lang))
}

/// The LaTeX preamble of the house style for what the converted document uses.
pub(crate) fn latex_preamble(ctx: &mut Ctx) -> String {
    let picture_keys: Vec<String> = ctx
        .used
        .iter()
        .filter_map(|u| u.strip_prefix("picture:"))
        .map(str::to_owned)
        .collect();
    let sources = ctx.tex_sources.clone();
    let pictures: Vec<&TexSource> = picture_keys.iter().filter_map(|k| sources.get(k)).collect();
    // a package the house preamble writes with its settings, when a picture needs it
    for name in ["siunitx", "mathtools", "graphicx"] {
        if loads(&pictures, name) {
            ctx.used.add(name);
        }
    }
    let ctx = &*ctx;
    let f = &ctx.facts;
    let pdf_lang = f.language();
    let lang = babel_of(f).unwrap_or("english");
    let paper = latex_paper(&f.paper).unwrap_or_else(|| "a4paper".to_owned());
    let mut groups = vec![class_group(ctx, &pictures, &paper)];
    if ctx.has_bibliography {
        groups.push(references_group(ctx, lang));
    }
    groups.push(page_group(ctx, lang));
    groups.push(maths_group(ctx));
    let own = own_lines(ctx);
    let figures = figures_group(ctx, &pictures);
    if !figures.is_empty() {
        groups.push([vec!["% Figures and tables".to_owned()], figures].concat());
    }
    let code = code_group(ctx);
    if !code.is_empty() {
        groups.push([vec!["% Code".to_owned()], code].concat());
    }
    let title = ctx.title_latex.as_deref().unwrap_or("");
    let author = f.author.as_deref().unwrap_or("");
    groups.push(vec![
        "% Links".to_owned(),
        commented(
            "\\usepackage[hidelinks]{hyperref}",
            "clickable cross-references and citations, without coloured boxes",
        ),
        commented(
            "\\hypersetup{",
            "details shown in the PDF viewer's document properties",
        ),
        format!("  pdftitle  = {{{}}},", ctx.pdf_title),
        format!("  pdfauthor = {{{}}},", escape_tex_text(author)),
        format!("  pdflang   = {{{pdf_lang}}}"),
        "}".to_owned(),
        format!(
            "\\usepackage[{}capitalise,noabbrev]{{cleveref}} % \\cref{{fig:x}} writes \"Figure 1.1\" for you; load after hyperref",
            cleveref_option(lang).map_or_else(String::new, |own| format!("{own},"))
        ),
    ]);
    let words = reference_words(lang, ctx.used.has("code"));
    if !words.is_empty() {
        groups.push(words);
    }
    if let Some(cjk) = ctx.cjk.filter(|_| f.lang == "zh") {
        groups.push(chinese_words(cjk.traditional, ctx.has_bibliography));
    }
    let mut head = Vec::new();
    if !title.is_empty() {
        head.push(format!("\\title{{{title}}}"));
    }
    let author_latex = ctx.author_latex.as_deref().filter(|a| !a.is_empty());
    if author_latex.is_some() || !author.is_empty() {
        head.push(format!(
            "\\author{{{}}}",
            author_latex.map_or_else(|| escape_tex_text(author), str::to_owned)
        ));
    }
    if let Some(date) = &ctx.date_latex {
        head.push(format!("\\date{{{date}}}"));
    }
    let mut parts: Vec<String> = groups.iter().map(|g| g.join("\n")).collect();
    if !own.is_empty() {
        parts.push(trim(&own.join("\n")).to_owned());
    }
    if !head.is_empty() {
        parts.push(head.join("\n"));
    }
    parts.join("\n\n")
}
