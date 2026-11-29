use super::*;

fn request(text: &str, language: Language) -> CompletionRequest {
    let cursor = text.find('|').expect("a cursor mark");
    CompletionRequest {
        text: text.replacen('|', "", 1),
        cursor,
        language: Some(language),
        file: "main.tex".into(),
        explicit: false,
        snippets: Vec::new(),
    }
}

fn labels(items: &[CompletionItem]) -> Vec<&str> {
    items.iter().map(|i| i.label.as_str()).collect()
}

fn ranked<'a>(req: &CompletionRequest, items: &'a [CompletionItem]) -> Vec<&'a str> {
    rank(items, &req.text, req.cursor)
        .into_iter()
        .map(|r| items[r.index].label.as_str())
        .collect()
}

const DOC: &str = "\\documentclass{article}\n\\usepackage{amsmath}\n\\begin{document}\n";

#[test]
fn commands_by_mode_and_name() {
    let req = request(
        &format!("{DOC}$\\alp|$\n\\end{{document}}"),
        Language::Latex,
    );
    let items = complete(&req, &ProjectWords::default());
    assert_eq!(ranked(&req, &items).first(), Some(&"\\alpha"));
    // \textbf doesn't work in maths
    let req = request(
        &format!("{DOC}$\\textb|$\n\\end{{document}}"),
        Language::Latex,
    );
    assert!(!labels(&complete(&req, &ProjectWords::default())).contains(&"\\textbf{}"));
    let req = request(
        &format!("{DOC}Some \\textb|\n\\end{{document}}"),
        Language::Latex,
    );
    let items = complete(&req, &ProjectWords::default());
    let bold = items
        .iter()
        .find(|i| i.label == "\\textbf{}")
        .expect("\\textbf in text");
    assert_eq!(
        bold.insert,
        CompletionInsert::Snippet("\\textbf{${1}}${0}".into())
    );
}

#[test]
fn an_escaped_backslash_starts_nothing() {
    let req = request(&format!("{DOC}50\\\\% \\\\\\al|"), Language::Latex);
    assert!(
        !complete(&req, &ProjectWords::default()).is_empty(),
        "after \\\\ a command starts"
    );
    let req = request(&format!("{DOC}\\\\al|"), Language::Latex);
    assert_eq!(complete(&req, &ProjectWords::default()), []);
}

#[test]
fn environments_keep_the_indent_and_the_open_one_closes() {
    let req = request(
        &format!("{DOC}\\begin{{fig|\n\\end{{document}}"),
        Language::Latex,
    );
    let items = complete(&req, &ProjectWords::default());
    let figure = items
        .iter()
        .find(|i| i.label == "\\begin{figure}")
        .expect("figure");
    let CompletionInsert::Snippet(body) = &figure.insert else {
        panic!("a snippet");
    };
    assert_eq!(
        body,
        "\\begin{figure}\n    \\centering\n    \\includegraphics[width=0.9\\linewidth]{${0}}\n    \\caption{}\n    \\label{fig:}\n\\end{figure}"
    );
    let req = request(
        &format!("{DOC}\\begin{{itemize}}\n\\item a\n\\end|"),
        Language::Latex,
    );
    let items = complete(&req, &ProjectWords::default());
    assert!(labels(&items).contains(&"\\end{itemize}"));
    // three letters of an environment's name offer it like a command
    let req = request(&format!("{DOC}\\itemiz|"), Language::Latex);
    let items = complete(&req, &ProjectWords::default());
    assert_eq!(labels(&items), ["\\begin{itemize}"]);
}

#[test]
fn labels_citations_and_files_in_braces() {
    let project = ProjectWords {
        scans: vec![scan_tex("intro.tex", "\\section{A}\\label{sec:intro}")],
        bib: vec![BibKey {
            key: "knuth84".into(),
            detail: "Knuth 1984".into(),
        }],
        files: vec![
            "main.tex".into(),
            "chapters/one.tex".into(),
            "fig/plot.png".into(),
        ],
        main_file: "main.tex".into(),
        ..ProjectWords::default()
    };
    let req = request(
        &format!("{DOC}\\label{{eq:own}} see \\cref{{s|}}"),
        Language::Latex,
    );
    let items = complete(&req, &project);
    assert_eq!(labels(&items), ["eq:own", "sec:intro"]);
    assert_eq!(items[1].detail.as_deref(), Some("intro.tex"));
    let req = request(&format!("{DOC}\\citep[p.~2]{{a, kn|}}"), Language::Latex);
    let items = complete(&req, &project);
    assert_eq!(labels(&items), ["knuth84"]);
    assert_eq!(&req.text[items[0].from..req.cursor], "kn");
    let req = request(&format!("{DOC}\\input{{|}}"), Language::Latex);
    assert_eq!(labels(&complete(&req, &project)), ["chapters/one"]);
    let req = request(&format!("{DOC}\\includegraphics{{|}}"), Language::Latex);
    assert_eq!(labels(&complete(&req, &project)), ["fig/plot.png"]);
}

#[test]
fn the_projects_own_commands_and_packages() {
    let project = ProjectWords {
        scans: vec![scan_tex(
            "macros.sty",
            "\\newcommand{\\R}{\\mathbb{R}}\\newcommand\\pair[2]{(#1,#2)}\\usepackage{siunitx}",
        )],
        ..ProjectWords::default()
    };
    let req = request(&format!("{DOC}$\\pai|$"), Language::Latex);
    let items = complete(&req, &project);
    assert_eq!(labels(&items), ["\\pair{}{}"]);
    assert_eq!(items[0].detail.as_deref(), Some("this project"));
    // siunitx's units in a unit argument
    let req = request(&format!("{DOC}\\qty{{3}}{{\\kilo|}}"), Language::Latex);
    let items = complete(&req, &project);
    assert_eq!(items[0].kind, CompletionKind::Unit);
    assert!(labels(&items).contains(&"\\kilogram"));
}

#[test]
fn typst_references_and_definitions() {
    let project = ProjectWords {
        bib: vec![BibKey {
            key: "smith20".into(),
            detail: String::new(),
        }],
        typst_labels: vec![("other.typ".into(), "fig-b".into())],
        ..ProjectWords::default()
    };
    let mut req = request(
        "#let area(r) = r * r\n= Intro <intro>\nSee @|",
        Language::Typst,
    );
    req.file = "main.typ".into();
    assert_eq!(
        labels(&complete(&req, &project)),
        ["smith20", "intro", "fig-b"]
    );
    // not an email address
    req = request("mail me@|", Language::Typst);
    assert_eq!(complete(&req, &project), []);
    req = request("#let area(r) = r * r\n#ar|", Language::Typst);
    let items = complete(&req, &project);
    assert_eq!(ranked(&req, &items).first(), Some(&"area"));
    // prose isn't code
    req = request("Some ar|", Language::Typst);
    assert_eq!(complete(&req, &project), []);
}

#[test]
fn markdown_offers_maths_commands_and_its_labels() {
    let req = request("Text $\\bet|$", Language::Markdown);
    assert!(labels(&complete(&req, &ProjectWords::default())).contains(&"\\beta"));
    let req = request("Prose \\sec|", Language::Markdown);
    assert_eq!(complete(&req, &ProjectWords::default()), []);
    let req = request("![A](a.png){#fig:a}\n\nSee @|", Language::Markdown);
    assert_eq!(labels(&complete(&req, &ProjectWords::default())), ["fig:a"]);
}

#[test]
fn server_items_merge_without_doubles_and_rank_by_their_own_start() {
    let own = vec![CompletionItem::new(
        "\\section{}",
        CompletionKind::Command,
        0,
    )];
    let mut dup = CompletionItem::new("section", CompletionKind::Command, 1);
    dup.server = true;
    let mut extra = CompletionItem::new("sectionmark", CompletionKind::Command, 1);
    extra.server = true;
    let merged = merge(&own, &[dup, extra]);
    assert_eq!(labels(&merged), ["\\section{}", "sectionmark"]);
    let ranks = rank(&merged, "\\sec", 4);
    assert_eq!(ranks.len(), 2);
    assert_eq!(ranks[0].ranges, vec![0..4]);
}

#[test]
fn tab_fills_in_the_shared_start() {
    assert_eq!(
        shared_start("\\beg", &["\\begin{figure}", "\\begin{table}"]),
        Some("\\begin{".into())
    );
    assert_eq!(shared_start("\\alpha", &["\\alpha"]), None);
}

#[test]
fn snippets_join_when_asked() {
    let mut req = request("th|", Language::Latex);
    req.explicit = true;
    req.snippets = crate::default_snippets();
    let items = complete(&req, &ProjectWords::default());
    assert!(items.iter().any(|i| i.kind == CompletionKind::Snippet));
}
