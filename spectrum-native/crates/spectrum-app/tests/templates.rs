//! The templates Spectrum ships (`../templates`): 2.8's `apps/backend/test/templates.test.js` (the manifest and
//! the static checks of each source), the points of `docs/LATEX_STYLE.md` and `docs/TYPST_STYLE.md` a reader can
//! check in the source, and every template compiled offline: LaTeX with Tectonic, Typst with Typst 0.15.1 as
//! PDF/UA-1. A missing engine skips its compiles with `skipped: <template>: <reason>`. The engines are Spectrum's
//! own (beside the app, then the data folder's downloads) or the PATH's, or `SPECTRUM_TECTONIC` and
//! `SPECTRUM_TYPST`. Markdown isn't compiled: neither the 2.8 test nor the guides ask for it.

// helpers outside #[test] functions, which clippy's test exemption doesn't reach
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use regex::Regex;
use serde_json::Value;
use spectrum_compile::{EngineManifest, Engines, bundled_dir, system_search_path};
use spectrum_core::AppPaths;

const VENUES: [&str; 5] = ["acl", "cvpr", "neurips", "icml", "arxiv"];
const TYPST_VERSION: &str = "0.15.1";

/// `LATEX_STYLE.md`'s preamble groups, in order.
const LATEX_GROUPS: [&str; 6] = [
    "References",
    "Page",
    "Maths",
    "Figures and tables",
    "Code",
    "Links",
];

/// `LATEX_STYLE.md`'s package order (Order), group by group.
const LATEX_PACKAGES: [&str; 35] = [
    "csquotes",
    "biblatex",
    "xurl",
    "geometry",
    "parskip",
    "babel",
    "iftex",
    "fontenc",
    "lmodern",
    "microtype",
    "amsmath",
    "amssymb",
    "mathtools",
    "amsthm",
    "graphicx",
    "subcaption",
    "float",
    "booktabs",
    "tabularx",
    "xltabular",
    "siunitx",
    "multirow",
    "makecell",
    "threeparttable",
    "tikz",
    "pgfplots",
    "pgfplotstable",
    "circuitikz",
    "tikz-cd",
    "xcolor",
    "listings",
    "algorithm",
    "algpseudocode",
    "hyperref",
    "cleveref",
];

/// `TYPST_STYLE.md`'s preamble groups, in order.
const TYPST_GROUPS: [&str; 9] = [
    "Packages",
    "Document",
    "References",
    "Page",
    "Maths",
    "Alt text",
    "Figures and tables",
    "Code",
    "Links",
];

fn shipped() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../templates")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap()
}

struct Template {
    id: String,
    main_file: String,
    category: String,
    featured: bool,
}

impl Template {
    fn dir(&self) -> PathBuf {
        shipped().join(&self.id)
    }

    fn main(&self) -> String {
        read(&self.dir().join(&self.main_file))
    }

    fn is_venue(&self) -> bool {
        VENUES.contains(&self.id.as_str())
    }

    /// Written in Traditional Chinese (Taiwan or Hong Kong): XeLaTeX with xeCJK, or Typst with
    /// `lang: "zh"`.
    fn is_zh_tw(&self) -> bool {
        self.id.contains("zh-tw") || self.id.contains("zh-hk") || self.id.contains("zh-cn")
    }
}

fn manifest() -> Value {
    serde_json::from_str(&read(&shipped().join("manifest.json"))).unwrap()
}

fn templates() -> Vec<Template> {
    manifest()["templates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| Template {
            id: t["id"].as_str().unwrap().to_owned(),
            main_file: t["mainFile"].as_str().unwrap().to_owned(),
            category: t["category"].as_str().unwrap().to_owned(),
            featured: t["featured"].as_bool().unwrap(),
        })
        .collect()
}

fn with_ext<'a>(all: &'a [Template], ext: &str) -> Vec<&'a Template> {
    all.iter()
        .filter(|t| {
            Path::new(&t.main_file)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(ext))
        })
        .collect()
}

/// The source without `%` comments (an escaped `\%` stays).
fn uncommented(tex: &str) -> String {
    re(r"(?m)(^|[^\\])%.*$").replace_all(tex, "$1").into_owned()
}

#[test]
fn the_manifest_has_a_folder_and_a_known_category_for_every_template() {
    let manifest = manifest();
    let categories: Vec<&str> = manifest["categories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        categories,
        [
            "all", "notes", "reports", "letters", "slides", "cv", "academic"
        ]
    );
    let all = templates();
    for t in &all {
        assert!(
            t.dir().join(&t.main_file).is_file(),
            "{}/{}",
            t.id,
            t.main_file
        );
        assert!(
            categories.contains(&t.category.as_str()) && t.category != "all",
            "{} is in {}",
            t.id,
            t.category
        );
    }
    for id in VENUES {
        let t = all.iter().find(|t| t.id == id).unwrap();
        assert_eq!(t.category, "academic", "{id}");
        assert!(!t.featured, "{id} is not featured");
    }
}

#[test]
fn every_latex_template_has_apa_references_and_a_usable_bibliography() {
    let biblatex = re(r"\\(?:usepackage|RequirePackage)\[([^\]]+)\]\{biblatex\}");
    let natbib = re(r"\\(?:usepackage|RequirePackage)(?:\[[^\]]*\])?\{natbib\}");
    let xurl = re(r"\\(?:usepackage|RequirePackage)\{xurl\}");
    let resource = re(r"\\addbibresource\{([^}]+)\}");
    for t in with_ext(&templates(), "tex") {
        let main = t.main();
        let mut source = main.clone();
        // ACL and CVPR load biblatex in their own style files
        for style in ["acl", "cvpr"] {
            if main.contains(&format!("{{{style}}}")) {
                source += &read(&t.dir().join(format!("{style}.sty")));
            }
        }
        let source = uncommented(&source);
        let options = biblatex
            .captures(&source)
            .map(|c| c[1].to_owned())
            .unwrap_or_default();
        assert!(
            options.contains("style=apa") && options.contains("backend=biber"),
            "{}",
            t.id
        );
        assert!(!natbib.is_match(&source), "{}: no natbib", t.id);
        let at = xurl.find(&source).map(|m| m.start());
        assert!(
            at.is_some_and(|at| source.find("{biblatex}").is_some_and(|b| at > b)),
            "{}: xurl follows biblatex",
            t.id
        );
        let bib = resource.captures(&main).map(|c| c[1].to_owned());
        assert!(
            bib.is_some_and(|bib| t.dir().join(bib).is_file()),
            "{}: bibliography exists",
            t.id
        );
        assert!(main.contains("\\printbibliography"), "{}", t.id);
        if source.contains("australian") {
            assert!(
                source.contains("\\DeclareLanguageMapping{australian}{british-apa}"),
                "{}",
                t.id
            );
        }
    }
}

#[test]
fn the_simple_document_is_an_11_pt_a4_article_with_25_mm_margins_and_single_spacing() {
    let simple = read(&shipped().join("simple-document/main.tex"));
    assert!(simple.contains("\\documentclass[11pt,a4paper]{article}"));
    assert!(simple.contains("margin=25mm"));
    assert!(!simple.contains("\\onehalfspacing"));
}

#[test]
fn the_typst_and_markdown_starters_are_self_contained() {
    let all = templates();
    let typst: Vec<&str> = with_ext(&all, "typ")
        .iter()
        .map(|t| t.id.as_str())
        .collect();
    assert_eq!(
        typst,
        [
            "typst-document",
            "typst-report",
            "typst-maths-notes",
            "typst-electronics-notes",
            "typst-coding-report",
            "typst-letter",
            "typst-cv",
            "typst-zh-tw-document",
            "typst-zh-tw-report",
            "typst-zh-hk-document",
            "typst-zh-hk-report",
            "typst-zh-cn-document",
            "typst-zh-cn-report"
        ]
    );
    let page = re(r#"#set page\(paper: "a4""#);
    let text = re(r#"#set text\(size: 1[01]pt, lang: "en", region: "AU"\)"#);
    let text_zh_tw = re(
        r#"#set text\(size: 11pt, lang: "zh", region: "TW", font: \("Libertinus Serif", "Noto Serif TC"\)\)"#,
    );
    let text_zh_hk = re(
        r#"#set text\(size: 11pt, lang: "zh", region: "HK", font: \("Libertinus Serif", "Noto Serif TC"\)\)"#,
    );
    let text_zh_cn = re(
        r#"#set text\(size: 11pt, lang: "zh", region: "CN", font: \("Libertinus Serif", "Noto Serif SC"\)\)"#,
    );
    let document = re(r"(?m)^#set document\(");
    // a project file such as alt-text.typ may be imported: it is shipped with the template
    let import = re(r"(?m)^\s*#import (.*)$");
    let own_file = re(r#"^"[\w-]+\.typ""#);
    let bibliography = re(
        r#"(?m)^#bibliography\("refs.bib", style: "apa"\)\n(?:$|\n#counter\(heading\)\.update\(0\))"#,
    );
    for id in &typst {
        let dir = shipped().join(id);
        let main = read(&dir.join("main.typ"));
        assert!(page.is_match(&main), "{id}: A4");
        if id.contains("zh-tw") {
            assert!(text_zh_tw.is_match(&main), "{id}: Taiwan Chinese");
        } else if id.contains("zh-hk") {
            assert!(text_zh_hk.is_match(&main), "{id}: Hong Kong Chinese");
        } else if id.contains("zh-cn") {
            assert!(text_zh_cn.is_match(&main), "{id}: Simplified Chinese");
        } else {
            assert!(text.is_match(&main), "{id}: Australian English");
        }
        assert!(document.is_match(&main), "{id}: PDF title and author");
        // drawings in diagrams/ are plain Typst too, so every template compiles offline
        for (file, source) in
            std::iter::once(("main.typ".to_owned(), main.clone())).chain(diagrams(&dir))
        {
            assert!(!source.contains("@preview"), "{id}/{file}: no packages");
            for c in import.captures_iter(&source) {
                assert!(own_file.is_match(&c[1]), "{id}/{file}: imports {}", &c[1]);
            }
        }
        // letters and CVs cite nothing; everything else ends with the APA bibliography, then any appendices
        if !["typst-letter", "typst-cv"].contains(id) {
            assert!(bibliography.is_match(&main), "{id}: bibliography");
            assert!(dir.join("refs.bib").is_file(), "{id}/refs.bib");
        }
    }

    let article = shipped().join("markdown-article");
    let markdown = read(&article.join("main.md"));
    assert!(markdown.starts_with("---\ntitle: "));
    assert!(markdown.contains("bibliography: refs.bib"));
    assert!(markdown.contains("[@Knuth1984]"));
    assert!(article.join("figures/example.png").is_file());
    assert!(article.join("refs.bib").is_file());
    // each Markdown starter: front matter, every label it refers to, every image and .bib it names
    let starters: Vec<&str> = with_ext(&all, "md").iter().map(|t| t.id.as_str()).collect();
    assert_eq!(
        starters,
        [
            "markdown-article",
            "markdown-report",
            "markdown-maths-notes",
            "markdown-slides"
        ]
    );
    let label = re(r"[{\s]#((?:fig|tbl|eq|sec):[\w-]+)");
    let reference = re(r"@((?:fig|tbl|eq|sec):[\w-]+)");
    let image = re(r"!\[[^\]]*\]\(([^)]+)\)");
    let bib = re(r"(?m)^bibliography: (.+)$");
    for id in &starters {
        let dir = shipped().join(id);
        let text = read(&dir.join("main.md"));
        assert!(text.starts_with("---\ntitle: "), "{id}");
        let labels: Vec<&str> = label
            .captures_iter(&text)
            .map(|c| c.get(1).unwrap().as_str())
            .collect();
        for c in reference.captures_iter(&text) {
            assert!(labels.contains(&&c[1]), "{id}: @{} has its label", &c[1]);
        }
        for c in image.captures_iter(&text) {
            assert!(dir.join(&c[1]).is_file(), "{id}: {}", &c[1]);
        }
        if let Some(c) = bib.captures(&text) {
            assert!(dir.join(c[1].trim()).is_file(), "{id}: {}", &c[1]);
        }
    }
    let slides = read(&shipped().join("markdown-slides/main.md"));
    assert!(re(r"(?m)^slides: true$").is_match(&slides));
}

/// A template's `diagrams/*.typ`, by name.
fn diagrams(dir: &Path) -> Vec<(String, String)> {
    std::fs::read_dir(dir.join("diagrams"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "typ"))
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                read(&p),
            )
        })
        .collect()
}

/// The order of the `% Heading` / `// Heading` lines that name a group: each later than the one before.
fn assert_groups_in_order(id: &str, source: &str, marker: &str, groups: &[&str]) {
    let mut last = None;
    for line in source.lines() {
        let Some(rest) = line.strip_prefix(marker) else {
            continue;
        };
        let Some(at) = groups
            .iter()
            .position(|g| rest == *g || rest.starts_with(&format!("{g}:")))
        else {
            continue;
        };
        assert!(
            last < Some(at),
            "{id}: the {:?} group is out of order",
            groups[at]
        );
        last = Some(at);
    }
}

/// A rule's comment starts at `column` (1-based), or one space after code too long for that.
fn assert_comment_column(id: &str, line: &str, comment: &str, column: usize) {
    let Some(at) = line.find(comment) else {
        panic!("{id}: no comment on {line:?}");
    };
    // the pattern may start with the space before the comment
    let at = at + comment.len() - comment.trim_start().len();
    let code = line[..at].trim_end();
    let (at, code) = (columns(&line[..at]), columns(code));
    if code < column - 1 {
        assert_eq!(
            at,
            column - 1,
            "{id}: comment not in column {column}: {line:?}"
        );
    } else {
        assert_eq!(at, code + 1, "{id}: one space before the comment: {line:?}");
    }
}

/// How wide `text` shows in a monospaced editor: a CJK character takes two columns.
fn columns(text: &str) -> usize {
    text.chars()
        .map(|c| match c {
            '\u{1100}'..='\u{115F}'
            | '\u{2E80}'..='\u{A4CF}'
            | '\u{AC00}'..='\u{D7A3}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{FF00}'..='\u{FF60}' => 2,
            _ => 1,
        })
        .sum()
}

fn check_zh_latex_style(id: &str, source: &str) {
    let (fonts, lang): (&[&str], &str) = if id.contains("zh-hk") {
        (
            &[
                "Chiron Hei HK",
                "PingFang HK",
                "Microsoft JhengHei",
                "Noto Serif CJK HK",
            ],
            r"pdflang\s*=\s*\{zh-HK\}",
        )
    } else if id.contains("zh-cn") {
        (
            &["PingFang SC", "Microsoft YaHei", "Noto Serif CJK SC"],
            r"pdflang\s*=\s*\{zh-CN\}",
        )
    } else {
        (
            &["PingFang TC", "Microsoft JhengHei", "Noto Serif CJK TC"],
            r"pdflang\s*=\s*\{zh-TW\}",
        )
    };
    assert!(
        source.contains("\\RequireXeTeX") && source.contains("\\usepackage{xeCJK}"),
        "{id}: xeCJK"
    );
    for f in fonts {
        assert!(
            source.contains(&format!("\\IfFontExistsTF{{{f}}}")),
            "{id}: {f}"
        );
    }
    assert!(
        !source.contains("{babel}") && re(lang).is_match(source),
        "{id}: lang"
    );
}

#[test]
fn the_latex_templates_follow_the_house_style() {
    let all = templates();
    let class = re(r"\\documentclass\[([^\]]*)\]\{(\w+)\}");
    let label = re(r"(?:\\label\{|\blabel=\{)([^}]+)\}");
    let cref = re(r"\\[cC]ref\{([^}]+)\}");
    let pdf_tex = re(
        r"\\ifPDFTeX[^\n]*\n\s*\\usepackage\[T1\]\{fontenc\}[^\n]*\n\s*\\usepackage\{lmodern\}[^\n]*\n\\fi",
    );
    let prefixed = re(r"^(ch|sec|app|eq|fig|tab|lst|alg|thm|lem|def|ex):[a-z0-9-]+$");
    for t in with_ext(&all, "tex").into_iter().filter(|t| !t.is_venue()) {
        let (id, main) = (t.id.as_str(), t.main());
        let source = uncommented(&main);
        let caps = class.captures(&source).unwrap();
        let beamer = &caps[2] == "beamer";
        let options = match (id, beamer) {
            (_, true) => "aspectratio=169,11pt",
            ("cv", _) => "10pt,a4paper",
            _ => "11pt,a4paper",
        };
        assert_eq!(&caps[1], options, "{id}: class options");
        assert!(
            beamer || ["article", "report"].contains(&&caps[2]),
            "{id}: class"
        );

        // the page: 25 mm, single spacing, Australian English; Beamer sets its own page and loads hyperref
        if beamer {
            for name in ["geometry", "parskip", "hyperref"] {
                assert!(
                    !source.contains(&format!("{{{name}}}")),
                    "{id}: no {name} in Beamer"
                );
            }
        } else {
            assert!(
                source.contains("\\usepackage[margin=25mm]{geometry}"),
                "{id}: 25 mm margins"
            );
        }
        if t.is_zh_tw() {
            check_zh_latex_style(id, &source);
        } else {
            assert!(
                source.contains("\\usepackage[australian]{babel}"),
                "{id}: babel"
            );
            assert!(
                re(r"pdflang\s*=\s*\{en-AU\}").is_match(&source),
                "{id}: pdflang"
            );
            assert!(
                pdf_tex.is_match(&main),
                "{id}: fontenc and lmodern for pdfLaTeX only"
            );
        }
        for banned in [
            "setspace",
            "onehalfspacing",
            "{inputenc}",
            "{physics}",
            "\\SI{",
            "$$",
            "eqnarray",
            "\\def\\",
            "\\hline",
            "\\eqref",
            "{subfig}",
            "{subfigure}",
            "\\begin{center}",
        ] {
            assert!(!source.contains(banned), "{id}: {banned}");
        }
        assert!(
            !re(r"\\ref\{").is_match(&source),
            "{id}: \\cref, never \\ref"
        );

        // the groups in order, every package commented in column 41, and in the guide's order
        assert_groups_in_order(id, &main, "% ", &LATEX_GROUPS);
        for line in main
            .lines()
            .filter(|l| l.trim_start().starts_with("\\usepackage"))
        {
            assert_comment_column(id, line, "% ", 41);
        }
        assert_latex_packages(id, &source, beamer);

        // labels have a type prefix, and every \cref names one
        let labels: Vec<&str> = label
            .captures_iter(&source)
            .map(|c| c.get(1).unwrap().as_str())
            .collect();
        for l in &labels {
            assert!(prefixed.is_match(l), "{id}: label {l} has no type prefix");
        }
        for c in cref.captures_iter(&source) {
            for r in c[1].split(',') {
                assert!(
                    labels.contains(&r.trim()),
                    "{id}: \\cref{{{r}}} has no label"
                );
            }
        }
    }
}

/// The packages in the guide's order, hyperref last but for cleveref, and each one's settings.
fn assert_latex_packages(id: &str, source: &str, beamer: bool) {
    let package = re(r"\\usepackage(?:\[[^\]]*\])?\{([^}]+)\}");
    let loaded: Vec<&str> = package
        .captures_iter(source)
        .map(|c| c.get(1).unwrap().as_str())
        .collect();
    let order: Vec<usize> = loaded
        .iter()
        .filter_map(|p| LATEX_PACKAGES.iter().position(|q| q == p))
        .collect();
    assert!(order.is_sorted(), "{id}: packages out of order: {loaded:?}");
    if let Some(at) = loaded.iter().position(|p| *p == "hyperref") {
        assert!(
            loaded[at + 1..].iter().all(|p| *p == "cleveref"),
            "{id}: hyperref, then only cleveref"
        );
        assert!(
            re(r"pdftitle\s*=").is_match(source) && re(r"pdfauthor\s*=").is_match(source),
            "{id}: PDF title and author"
        );
        if id != "cv" {
            assert!(
                source.contains("\\usepackage[hidelinks]{hyperref}"),
                "{id}: hidelinks"
            );
        }
    }
    if loaded.contains(&"cleveref") {
        assert!(
            source.contains("\\usepackage[capitalise,noabbrev]{cleveref}"),
            "{id}: cleveref options"
        );
    }
    if loaded.contains(&"siunitx") {
        assert!(
            re(r"\\sisetup\{.*group-digits=integer").is_match(source),
            "{id}: \\sisetup"
        );
    }
    if loaded.contains(&"pgfplots") {
        assert!(
            source.contains("\\pgfplotsset{compat=1.18}"),
            "{id}: pgfplots compat"
        );
    }
    if loaded.contains(&"listings") && !beamer {
        assert!(
            source.contains("\\lstdefinestyle{report}")
                && source.contains("\\lstset{style=report}"),
            "{id}: listings report style"
        );
    }
    if loaded.contains(&"algpseudocode") {
        assert!(
            source.contains("\\algrenewcommand\\algorithmicrequire{\\textbf{Input:}}"),
            "{id}: Input"
        );
        assert!(
            source.contains("\\algrenewcommand\\algorithmicensure{\\textbf{Output:}}"),
            "{id}: Output"
        );
    }
}

#[test]
fn the_typst_templates_follow_the_house_style() {
    let all = templates();
    for t in with_ext(&all, "typ") {
        let (id, dir, main) = (t.id.as_str(), t.dir(), t.main());
        let margin = if id == "typst-cv" {
            "margin: (x: 20mm, y: 18mm)"
        } else {
            "margin: 25mm"
        };
        assert!(main.contains(margin), "{id}: {margin}");
        // outside code blocks, whose C may hold /* ... */
        let outside_code = main.split("```").step_by(2).collect::<String>();
        assert!(!outside_code.contains("/*"), "{id}: line comments only");
        assert_groups_in_order(id, &main, "// ", &TYPST_GROUPS);
        for line in main.lines() {
            if (line.starts_with("#set ") || line.starts_with("#show "))
                && !line.starts_with("#show: ")
            {
                assert_comment_column(id, line, " // ", 49);
            }
        }
        // maths needs its spoken words for PDF/UA-1, from the shipped alt-text.typ
        if main.contains('$') {
            assert!(
                main.contains("#import \"alt-text.typ\": alt-text\n#show: alt-text"),
                "{id}: alt text"
            );
            assert!(dir.join("alt-text.typ").is_file(), "{id}/alt-text.typ");
        }
        for figure in figures(&main) {
            let body = figure
                .lines()
                .skip(1)
                .map(str::trim)
                .find(|l| !l.is_empty() && !l.starts_with("//"))
                .unwrap_or_default();
            let first = figure["#figure(".len()..].trim_start();
            let drawn = !(first.starts_with("table(")
                || first.starts_with("kind:")
                || body.starts_with("```")
                || body.starts_with("table("));
            if drawn {
                assert!(
                    figure.contains("alt: \""),
                    "{id}: a figure without alt text: {figure:.60}"
                );
            }
        }
    }
}

/// Each `#figure(...)` call, by its balanced brackets.
fn figures(source: &str) -> Vec<&str> {
    source
        .match_indices("#figure(")
        .filter_map(|(start, _)| {
            let mut depth = 0;
            for (i, c) in source[start..].char_indices() {
                match c {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(&source[start..=start + i]);
                        }
                    }
                    _ => {}
                }
            }
            None
        })
        .collect()
}

#[test]
fn the_markdown_starters_use_the_house_page() {
    for t in with_ext(&templates(), "md") {
        let main = t.main();
        let front = main.split("\n---\n").next().unwrap();
        assert!(
            front.contains("\nlang: en-AU\n"),
            "{}: Australian English",
            t.id
        );
        if !front.contains("\nslides: true") {
            for key in ["papersize: a4", "fontsize: 11pt", "geometry: margin=25mm"] {
                assert!(front.contains(&format!("\n{key}\n")), "{}: {key}", t.id);
            }
        }
    }
}

#[test]
fn bibliography_keys_are_spectrum_s_author_year_keys() {
    let entry = re(r"(?m)^@(\w+)\{([^,\s]+),");
    let key = re(r"^[A-Z][A-Za-z]*\d{4}[a-z]?$");
    for t in templates().iter().filter(|t| !t.is_venue()) {
        for name in ["references.bib", "refs.bib"] {
            let file = t.dir().join(name);
            if !file.is_file() {
                continue;
            }
            for c in entry.captures_iter(&read(&file)) {
                if !c[1].eq_ignore_ascii_case("string") {
                    assert!(key.is_match(&c[2]), "{}/{name}: key {}", t.id, &c[2]);
                }
            }
        }
    }
}

// ----- compiles

/// The CJK fonts Spectrum ships: `SPECTRUM_FONTS_DIR`, or where `cargo xtask` downloads them, in this
/// checkout or the one a worktree sits in.
fn cjk_fonts() -> Option<PathBuf> {
    let has = |d: &Path| d.join("NotoSerifTC-Regular.otf").is_file();
    if let Some(dir) = std::env::var_os("SPECTRUM_FONTS_DIR").map(PathBuf::from) {
        return has(&dir).then_some(dir);
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .flat_map(|a| {
            [
                a.join("target/fonts"),
                a.join("spectrum-native/target/fonts"),
            ]
        })
        .find(|d| has(d))
}

fn engines() -> Option<Engines> {
    let paths = AppPaths::system().ok()?;
    let manifest = EngineManifest::bundled().ok()?;
    Some(Engines::new(
        &paths,
        bundled_dir(),
        system_search_path(),
        &manifest,
    ))
}

fn command(program: &Path) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command
}

fn text_of(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// A copy of the template in a fresh temp folder.
fn copy_of(t: &Template) -> tempfile::TempDir {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                copy(&path, &to.join(entry.file_name()));
            } else {
                std::fs::copy(&path, to.join(entry.file_name())).unwrap();
            }
        }
    }
    let dir = tempfile::tempdir().unwrap();
    copy(&t.dir(), dir.path());
    dir
}

/// Runs `compile` for each template at once, printing a skip and collecting the failures.
fn compile_each(list: &[&Template], compile: impl Fn(&Template) -> Result<(), Outcome> + Sync) {
    let failures: Vec<String> = std::thread::scope(|s| {
        let runs: Vec<_> = list
            .iter()
            .map(|t| s.spawn(|| (t.id.clone(), compile(t))))
            .collect();
        runs.into_iter()
            .filter_map(|run| match run.join().unwrap() {
                (_, Ok(())) => None,
                (id, Err(Outcome::Skipped(reason))) => {
                    eprintln!("skipped: {id}: {reason}");
                    None
                }
                (id, Err(Outcome::Failed(log))) => Some(format!("{id}:\n{log}")),
            })
            .collect()
    });
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

enum Outcome {
    Skipped(String),
    Failed(String),
}

#[test]
fn every_latex_template_compiles_offline_with_tectonic() {
    let engines = engines();
    let tectonic = std::env::var_os("SPECTRUM_TECTONIC")
        .map(PathBuf::from)
        .or_else(|| engines.as_ref()?.tectonic());
    // Tectonic runs biber from the PATH; Spectrum's own matches Tectonic's bundled biblatex
    let biber = engines
        .as_ref()
        .and_then(|e| Some((e.tectonic_biber()?, e.biber_cache())));
    let missing = re(r"failed to open input file \S+|File `[^']+' not found");
    let all = templates();
    compile_each(&with_ext(&all, "tex"), |t| {
        let Some(tectonic) = &tectonic else {
            return Err(Outcome::Skipped(
                "no Tectonic (built in, on the PATH or SPECTRUM_TECTONIC)".into(),
            ));
        };
        let dir = copy_of(t);
        let mut run = command(tectonic);
        run.args(["--only-cached", "--keep-logs", "--outdir"])
            .arg(dir.path())
            .arg(&t.main_file)
            .current_dir(dir.path());
        // as Spectrum does in every compile
        let fonts = cjk_fonts();
        if let Some(fonts) = &fonts {
            run.arg("-Z")
                .arg(format!("search-path={}", fonts.display()));
        }
        if let Some((biber, cache)) = &biber {
            let path = std::env::var_os("PATH").unwrap_or_default();
            let dirs = biber
                .parent()
                .map(Path::to_path_buf)
                .into_iter()
                .chain(std::env::split_paths(&path));
            run.env("PATH", std::env::join_paths(dirs).unwrap_or(path));
            run.env("PAR_GLOBAL_TMPDIR", cache);
        }
        let output = run
            .output()
            .map_err(|e| Outcome::Skipped(format!("Tectonic didn't start: {e}")))?;
        let text = text_of(&output);
        // ponytail: offline, a file the bundle has but the cache lacks reads as missing, the same as a package
        // that doesn't exist; a typo'd package skips here rather than fails
        if !output.status.success()
            && let Some(file) = missing.find(&text)
        {
            return Err(Outcome::Skipped(format!(
                "Tectonic's cache lacks a file ({}); compile once online",
                file.as_str()
            )));
        }
        if text.contains("compat matrix") {
            return Err(Outcome::Skipped("the Biber found doesn't match Tectonic's biblatex; download Spectrum's in Settings › Engines".into()));
        }
        let stem = Path::new(&t.main_file).with_extension("");
        let log = std::fs::read_to_string(dir.path().join(stem.with_extension("log")))
            .unwrap_or_default();
        let undefined = re(
            r"(?i)undefined references|Citation `[^']*' .*undefined|Reference `[^']*' .*undefined",
        )
        .find(&log);
        // a character no loaded font has prints as nothing (TeX's nullfont misses are Beamer's own)
        let missing = log
            .lines()
            .find(|l| l.starts_with("Missing character") && !l.contains("nullfont"));
        // content-09, from the 3.1 audit: the same font on every computer
        let own_font = match t.id.as_str() {
            "zh-cn-slides" => "[NotoSansSC-Regular.otf]",
            id if id.starts_with("zh-cn") => "[NotoSerifSC-Regular.otf]",
            "zh-tw-slides" => "[NotoSansTC-Regular.otf]",
            id if id.starts_with("zh-tw") => "[NotoSerifTC-Regular.otf]",
            _ => "",
        };
        if fonts.is_some() && !log.contains(own_font) {
            return Err(Outcome::Failed(format!("not printed in {own_font}")));
        }
        if !output.status.success()
            || !dir.path().join(stem.with_extension("pdf")).is_file()
            || undefined.is_some()
            || missing.is_some()
        {
            return Err(Outcome::Failed(format!(
                "{text}{}",
                missing.unwrap_or_default()
            )));
        }
        Ok(())
    });
}

#[test]
fn every_typst_template_compiles_offline_with_typst_0_15_1_as_pdf_ua_1() {
    let engines = engines();
    let typst = std::env::var_os("SPECTRUM_TYPST")
        .map(PathBuf::from)
        .or_else(|| engines.as_ref()?.typst(None))
        .or_else(|| engines.as_ref()?.find("typst"));
    let version = typst.as_ref().and_then(|typst| {
        let output = command(typst).arg("--version").output().ok()?;
        Some(String::from_utf8_lossy(&output.stdout).into_owned())
    });
    let all = templates();
    compile_each(&with_ext(&all, "typ"), |t| {
        let (Some(typst), Some(version)) = (&typst, &version) else {
            return Err(Outcome::Skipped(
                "no Typst (built in, on the PATH or SPECTRUM_TYPST)".into(),
            ));
        };
        if version.split_whitespace().nth(1) != Some(TYPST_VERSION) {
            return Err(Outcome::Skipped(format!(
                "needs Typst {TYPST_VERSION}, found {}",
                version.trim()
            )));
        }
        // the Chinese starters use the CJK fonts Spectrum ships, which Spectrum hands Typst in every compile
        let cjk: Vec<std::ffi::OsString> = if t.is_zh_tw() {
            let Some(fonts) = cjk_fonts() else {
                return Err(Outcome::Skipped(
                    "no bundled CJK fonts (SPECTRUM_FONTS_DIR, or target/fonts)".into(),
                ));
            };
            vec!["--font-path".into(), fonts.into_os_string()]
        } else {
            Vec::new()
        };
        let dir = copy_of(t);
        // no packages (an empty package folder) and Typst's own fonts only, so it is the same on every computer
        let packages = tempfile::tempdir().unwrap();
        let output = command(typst)
            .args([
                "compile",
                "--pdf-standard",
                "ua-1",
                "--ignore-system-fonts",
                "--root",
            ])
            .arg(dir.path())
            .arg("--package-path")
            .arg(packages.path())
            .arg("--package-cache-path")
            .arg(packages.path())
            .args(&cjk)
            .arg(dir.path().join(&t.main_file))
            .arg(dir.path().join("main.pdf"))
            .output()
            .map_err(|e| Outcome::Skipped(format!("Typst didn't start: {e}")))?;
        let text = text_of(&output);
        if !output.status.success()
            || text.contains("warning")
            || !dir.path().join("main.pdf").is_file()
        {
            return Err(Outcome::Failed(text));
        }
        Ok(())
    });
}
