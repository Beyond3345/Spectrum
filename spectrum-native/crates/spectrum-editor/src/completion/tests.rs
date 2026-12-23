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
        locale: spectrum_i18n::Locale::EnAu,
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
    // maths-only environments in maths, never in text
    let req = request(&format!("{DOC}$$\\begin{{alig|}}$$"), Language::Latex);
    let found = labels(&complete(&req, &ProjectWords::default())).join(" ");
    assert!(found.contains("{aligned}") && !found.contains("{align}"));
    let req = request(&format!("{DOC}\\begin{{alig|"), Language::Latex);
    let found = labels(&complete(&req, &ProjectWords::default())).join(" ");
    assert!(found.contains("{align}") && !found.contains("{aligned}"));
}

#[test]
fn a_slash_in_prose_lists_commands() {
    let req = request(&format!("{DOC}Some /sectio|"), Language::Latex);
    assert!(labels(&complete(&req, &ProjectWords::default())).contains(&"\\section{}"));
    // a path's slash lists nothing
    let req = request(&format!("{DOC}see a/sectio|"), Language::Latex);
    assert_eq!(complete(&req, &ProjectWords::default()).len(), 0);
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
    let req = request(&format!("{DOC}\\usepackage{{amssy|}}"), Language::Latex);
    assert!(labels(&complete(&req, &project)).contains(&"amssymb"));
}

/// I32: xjyutping's commands and `jyutpingscope` once the document loads the package (as 2.8's
/// `latexCommands.ts`; spectrum-convert's `XJYUTPING_COMMANDS` is the same list).
#[test]
fn xjyutping_commands_once_the_package_is_loaded() {
    let wanted = [
        "\\xjyutping*{}",
        "\\xjyutping{}{}",
        "\\setjyutping{}{}",
        "\\xjyutpingsetup{}",
        "\\disablejyutping",
        "\\enablejyutping",
    ];
    let loaded = "\\documentclass{article}\n\\usepackage{xeCJK}\n\\usepackage{xjyutping}\n\\begin{document}\n";
    let req = request(
        &format!("{loaded}我哋 \\|\n\\end{{document}}"),
        Language::Latex,
    );
    let found = labels(&complete(&req, &ProjectWords::default()))
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    for name in wanted {
        assert!(found.iter().any(|l| l == name), "{name} in {found:?}");
    }
    let req = request(
        &format!("{loaded}\\xjyut|\n\\end{{document}}"),
        Language::Latex,
    );
    let items = complete(&req, &ProjectWords::default());
    assert_eq!(ranked(&req, &items).first(), Some(&"\\xjyutping*{}"));
    let req = request(&format!("{loaded}\\begin{{jyut|"), Language::Latex);
    assert!(labels(&complete(&req, &ProjectWords::default())).contains(&"\\begin{jyutpingscope}"));
    // without the package they stay out of the list
    let req = request(
        &format!("{DOC}\\xjyut|\n\\end{{document}}"),
        Language::Latex,
    );
    let items = complete(&req, &ProjectWords::default());
    assert!(!labels(&items).iter().any(|l| l.contains("jyutping")));
}

#[test]
fn the_projects_own_commands_and_packages() {
    let project = ProjectWords {
        scans: vec![scan_tex(
            "macros.sty",
            "\\newcommand{\\R}{\\mathbb{R}}\\newcommand\\pair[2]{(#1,#2)}\\DeclareMathOperator{\\trace}{tr}\\usepackage{siunitx}",
        )],
        ..ProjectWords::default()
    };
    let req = request(&format!("{DOC}$\\pai|$"), Language::Latex);
    let items = complete(&req, &project);
    assert_eq!(labels(&items), ["\\pair{}{}"]);
    assert_eq!(items[0].detail.as_deref(), Some("this project"));
    let req = request(&format!("{DOC}$\\trac|$"), Language::Latex);
    assert!(labels(&complete(&req, &project)).contains(&"\\trace"));
    // siunitx's units in a unit argument
    let req = request(&format!("{DOC}\\qty{{3}}{{\\kilo|}}"), Language::Latex);
    let items = complete(&req, &project);
    assert_eq!(items[0].kind, CompletionKind::Unit);
    assert!(labels(&items).contains(&"\\kilogram"));
}

/// 2.8's `envs.check.ts` xr case: the tutorial offers the notes' labels (and those of the files
/// they `\input`) prefixed; the notes link back, which isn't followed.
#[test]
fn a_linked_documents_labels_come_with_its_prefix() {
    assert_eq!(
        scan_tex(
            "a.tex",
            "\\externaldocument[notes:]{Lecture_Notes}\n\\zexternaldocument*[A-][http://x.org/a.pdf]{sub/other.tex}\n\\externaldocument{plain}\n% \\externaldocument[x:]{gone}"
        )
        .externals,
        [
            ("notes:".into(), "Lecture_Notes".into()),
            ("A-".into(), "sub/other.tex".into()),
            (String::new(), "plain".into())
        ]
    );
    let mut scans = vec![
        scan_tex(
            "unit/tutorial.tex",
            "\\usepackage{xr-hyper}\n\\externaldocument[notes:]{notes}\n\\label{q:one}",
        ),
        scan_tex(
            "unit/notes.tex",
            "\\externaldocument[tut:]{tutorial}\n\\label{eq:ohm}\n\\input{ch1}",
        ),
        scan_tex("unit/ch1.tex", "\\label{sec:one}"),
    ];
    link_external_labels(&mut scans);
    let linked: Vec<_> = scans[3..]
        .iter()
        .map(|s| (s.file.as_str(), s.labels.clone()))
        .collect();
    assert_eq!(
        linked,
        [
            (
                "unit/notes.tex",
                vec!["notes:eq:ohm".to_owned(), "notes:sec:one".to_owned()]
            ),
            ("unit/tutorial.tex", vec!["tut:q:one".to_owned()]),
        ]
    );
    let project = ProjectWords {
        scans,
        ..ProjectWords::default()
    };
    let req = request(&format!("{DOC}\\eqref{{notes:|}}"), Language::Latex);
    let items = complete(&req, &project);
    assert_eq!(
        &ranked(&req, &items)[..2],
        ["notes:eq:ohm", "notes:sec:one"]
    );
    let ohm = items.iter().find(|i| i.label == "notes:eq:ohm");
    assert_eq!(ohm.and_then(|i| i.detail.as_deref()), Some("notes.tex"));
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
    // citation keys inside brackets
    let project = ProjectWords {
        bib: vec![BibKey {
            key: "knuth84".into(),
            detail: String::new(),
        }],
        ..ProjectWords::default()
    };
    let req = request("As shown [@kn|", Language::Markdown);
    assert_eq!(labels(&complete(&req, &project)), ["knuth84"]);
    let req = request("See [@a; @|", Language::Markdown);
    assert_eq!(labels(&complete(&req, &project)), ["knuth84"]);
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

/// Z4: the library is searched once three letters of a key are typed in a citation's braces, and
/// its items list under the project's own whatever they score.
#[test]
fn the_library_is_asked_after_three_letters_and_listed_last() {
    let at = |text: &str| {
        let cursor = text.find('|').expect("a cursor mark");
        let text = text.replacen('|', "", 1);
        library_query(&text, cursor).map(|(from, typed)| (from, typed.to_owned()))
    };
    assert_eq!(at("\\cite{va|}"), None, "two letters");
    assert_eq!(at("\\cite{vas|}"), Some((6, "vas".into())));
    assert_eq!(
        at("\\parencite[p.~3]{knuth84, vas|}"),
        Some((26, "vas".into()))
    );
    assert_eq!(at("\\ref{sec|}"), None, "not a citation");
    assert_eq!(at("\\setcitestyle{aut|}"), None);
    assert_eq!(at("\\cite{vas} more|"), None, "outside the braces");

    let text = "\\cite{vas}";
    let mut library = CompletionItem::new("vaswani2017", CompletionKind::Citation, 6);
    library.filter = Some("vaswani2017 Attention Is All You Need Ashish Vaswani 2017".into());
    library.library = Some("ABCD1234".into());
    let own = CompletionItem::new("vasquez", CompletionKind::Citation, 6);
    let items = [library, own];
    let order: Vec<&str> = rank(&items, text, 9)
        .into_iter()
        .map(|r| items[r.index].label.as_str())
        .collect();
    assert_eq!(order, ["vasquez", "vaswani2017"]);
}

#[test]
fn files_are_named_from_the_main_files_folder_and_options_label() {
    let project = ProjectWords {
        files: ["paper/img/a.png", "figures/b.png", "paper/main.tex"]
            .map(str::to_owned)
            .to_vec(),
        main_file: "paper/main.tex".into(),
        ..ProjectWords::default()
    };
    let req = request(&format!("{DOC}\\includegraphics{{|}}"), Language::Latex);
    let items = complete(&req, &project);
    assert_eq!(labels(&items), ["img/a.png", "../figures/b.png"]);

    let src = "\\begin{lstlisting}[language=C, label={lst:a}, caption=x]\n\\end{lstlisting}\n\\label{b}\n\\begin{frame}<1>[fragile,label=intro]{T}\n\\begin{minted}[label=Shown]{c}";
    assert_eq!(scan_tex("m.tex", src).labels, ["lst:a", "b", "intro"]);
}
