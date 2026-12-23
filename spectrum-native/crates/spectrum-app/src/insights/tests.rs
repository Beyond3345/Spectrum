//! The scan and the counts against small documents (2.8.1's `insights.check.ts` cases).

use super::scan::{
    Flag, Insights, Place, Problems, heading_numbers, metadata_text, read_minutes, scan,
    with_numbers,
};
use super::{grouped, parse_headings, parse_labels, parse_texcount, problems_sentence};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

fn scan_files(doc: &str, files: &[(&str, &str)]) -> Insights {
    let texts: HashMap<PathBuf, String> = files
        .iter()
        .map(|(p, t)| (PathBuf::from(p), (*t).to_owned()))
        .collect();
    let set: HashSet<PathBuf> = texts.keys().cloned().collect();
    scan(Path::new(doc), &set, &mut |p: &Path| texts.get(p).cloned())
}

const MAIN: &str = r"\documentclass{article}
\title{Domains and \emph{Co-domains}}
\author{A. Student\thanks{Uni} \and B. Writer\\ Faculty}
\date{May 2026}
\begin{document}
\begin{abstract}
We look at maps -- see Section~\ref{sec:intro}.
\end{abstract}
\begin{keywords}
maps, sets; functions
\end{keywords}
\section{Introduction}\label{sec:intro}
Words here \cite{knuth, lamport} and \cite{knuth}.
\input{chapters/two}
\section*{Thanks}
\begin{figure}
  \caption{The graph of $f$.}\label{fig:plot}
\end{figure}
\label{unused}\label{twice}\label{twice}
See \ref{fig:plot} and \ref{nowhere}.
\end{document}
";

const TWO: &str = r"\section{Background}
\label{sec:two}
\begin{align}
  a &= b \label{eq:a} \\
  c &= d \nonumber \\
  e &= f
\end{align}
\begin{equation}
x = 1
\end{equation}
\cite{missing}
% TODO check the proof
";

fn latex() -> Insights {
    scan_files(
        "main.tex",
        &[
            ("main.tex", MAIN),
            ("chapters/two.tex", TWO),
            (
                "refs.bib",
                "@book{knuth, title={T}}\n@book{lamport, title={L}}\n",
            ),
        ],
    )
}

#[test]
fn latex_headings_in_reading_order_with_labels() {
    let i = latex();
    let titles: Vec<_> = i
        .headings
        .iter()
        .map(|h| (h.text.as_str(), h.label.as_deref(), h.starred))
        .collect();
    assert_eq!(
        titles,
        [
            ("Introduction", Some("sec:intro"), false),
            ("Background", Some("sec:two"), false),
            ("Thanks", None, true),
        ]
    );
    assert_eq!(i.headings[1].file, Path::new("chapters/two.tex"));
    assert_eq!(i.sections.len(), 3, "the top level gets bars");
}

#[test]
fn latex_floats_equations_and_citations() {
    let i = latex();
    assert_eq!(i.figures.len(), 1);
    assert_eq!(i.figures[0].label.as_deref(), Some("fig:plot"));
    assert!(i.figures[0].text.contains("graph"));
    // align: two numbered lines (\nonumber skipped), then the equation
    let eq: Vec<_> = i
        .equations
        .iter()
        .map(|e| (e.text.as_str(), e.label.as_deref()))
        .collect();
    assert_eq!(
        eq,
        [("a &= b", Some("eq:a")), ("e &= f", None), ("x = 1", None)]
    );
    let cites: Vec<_> = i
        .citations
        .iter()
        .map(|c| (c.key.as_str(), c.count, c.missing))
        .collect();
    assert_eq!(
        cites,
        [
            ("knuth", 2, false),
            ("lamport", 1, false),
            ("missing", 1, true)
        ]
    );
    assert_eq!(i.todos.len(), 1);
    assert_eq!(i.todos[0].file, Path::new("chapters/two.tex"));
}

#[test]
fn latex_label_problems() {
    let i = latex();
    let flag = |name: &str| {
        i.labels
            .iter()
            .find(|l| l.text == name)
            .and_then(|l| l.flag)
    };
    assert_eq!(flag("unused"), Some(Flag::Unused));
    assert_eq!(flag("twice"), Some(Flag::Duplicate));
    assert_eq!(flag("fig:plot"), None);
    assert_eq!(
        i.problems,
        Problems {
            unresolved: 1,
            missing: 1,
            twice: 1,
            unused: 3
        }
    );
    assert_eq!(
        problems_sentence(i.problems, spectrum_i18n::Locale::EnAu).as_deref(),
        Some(
            "1 reference to no label, 1 citation not in the .bib, 1 label defined more than once and 3 labels never referred to"
        )
    );
}

#[test]
fn latex_metadata() {
    let m = latex().metadata;
    assert_eq!(m.title, "Domains and Co-domains");
    assert_eq!(m.authors, ["A. Student", "B. Writer"]);
    assert_eq!(m.date, "May 2026");
    assert_eq!(m.keywords, ["maps", "sets", "functions"]);
    let labels = HashMap::from([(
        "sec:intro".to_owned(),
        Place {
            number: "1".into(),
            page: "2".into(),
        },
    )]);
    assert_eq!(
        with_numbers(&m.abstract_text, &labels),
        "We look at maps – see Section 1."
    );
    assert!(
        metadata_text(&m, &labels)
            .starts_with("Title: Domains and Co-domains\nAuthors: A. Student; B. Writer\n")
    );
}

#[test]
fn typst_document() {
    let main = r#"#set document(title: [A *bold* title], author: ("Ann", "Bo"), keywords: "x, y", date: "2026")
= Intro <intro>
See @intro and @knuth, #cite(<lamport>).
#figure(image("a.png"), caption: [A plot]) <fig:a>
$ x = 1 $
Inline $y$.
#include "more.typ"
"#;
    let i = scan_files("main.typ", &[("main.typ", main), ("more.typ", "= More\n")]);
    let heads: Vec<_> = i
        .headings
        .iter()
        .map(|h| (h.text.as_str(), h.label.as_deref()))
        .collect();
    assert_eq!(heads, [("Intro", Some("intro")), ("More", None)]);
    assert_eq!(i.figures.len(), 1);
    assert_eq!(i.figures[0].label.as_deref(), Some("fig:a"));
    assert_eq!(i.equations.len(), 1, "block maths only");
    let keys: Vec<_> = i.citations.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(keys, ["knuth", "lamport"]);
    assert_eq!(i.metadata.title, "A bold title");
    assert_eq!(i.metadata.authors, ["Ann", "Bo"]);
    assert_eq!(i.metadata.keywords, ["x", "y"]);
    assert_eq!(i.metadata.date, "2026");
}

#[test]
fn markdown_document() {
    let main = "---\ntitle: \"Notes\"\nauthor:\n  - name: Ann\n  - Bo\nkeywords: [a, b]\nabstract: |\n  Short\n  text.\n---\n# One {#sec:one}\n\nSome words [@knuth; @fig:x].\n\n![A cat](cat.png){#fig:cat}\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nTable: Numbers {#tbl:n}\n\n$$ x $$ {#eq:x}\n\n```\ncode words\n```\n";
    let i = scan_files("doc.md", &[("doc.md", main)]);
    assert_eq!(i.metadata.title, "Notes");
    assert_eq!(i.metadata.authors, ["Ann", "Bo"]);
    assert_eq!(i.metadata.keywords, ["a", "b"]);
    assert_eq!(i.metadata.abstract_text, "Short text.");
    assert_eq!(i.headings[0].label.as_deref(), Some("sec:one"));
    assert_eq!(i.figures[0].label.as_deref(), Some("fig:cat"));
    assert_eq!(i.tables[0].label.as_deref(), Some("tbl:n"));
    assert_eq!(i.equations[0].label.as_deref(), Some("eq:x"));
    assert_eq!(i.citations.len(), 1);
    // "One" and "Some words": code, citations, the table rule and the front matter don't count
    assert_eq!(i.words.in_headers, 1);
    assert_eq!(i.words.maths_display, 1);
    assert_eq!(i.labels.len(), 4);
}

#[test]
fn aux_numbers_and_pages() {
    let aux = r"\newlabel{sec:intro}{{1}{2}{Intro}{section.1}{}}
\newlabel{fig:a}{{\textup {(a)}}{3}}
\newlabel{fig:a@cref}{{[figure][1][]1}{[1][3][]3}}
\@writefile{toc}{\contentsline {section}{\numberline {1}Intro}{2}{section.1}\protected@file@percent }
\@writefile{toc}{\contentsline {section}{Thanks}{5}{}}
";
    let labels = parse_labels(aux);
    assert_eq!(
        labels["sec:intro"],
        Place {
            number: "1".into(),
            page: "2".into()
        }
    );
    assert_eq!(labels["fig:a"].number, "(a)");
    assert!(!labels.contains_key("fig:a@cref"));
    let toc = parse_headings(aux);
    assert_eq!(toc.len(), 2);
    assert_eq!(
        toc[0].1,
        Place {
            number: "1".into(),
            page: "2".into()
        }
    );
    assert_eq!(toc[1].1.number, "");
    // the unlabelled Background heading gets its number from the contents
    let i = latex();
    let toc = vec![
        (
            "section".to_owned(),
            Place {
                number: "1".into(),
                page: "1".into(),
            },
        ),
        (
            "section".to_owned(),
            Place {
                number: "2".into(),
                page: "3".into(),
            },
        ),
    ];
    let numbers = heading_numbers(&i.headings, &toc);
    assert_eq!(numbers[&1].number, "2");
    assert!(!numbers.contains_key(&2), "a starred heading has no number");
}

#[test]
fn texcount_summary() {
    let out = "File: main.tex\nWords in text: 1\nTotal\nWords in text: 120\nWords in headers: 8\nWords outside text (captions, etc.): 12\nNumber of math inlines: 3\nNumber of math displayed: 2\n";
    let w = parse_texcount(out);
    assert_eq!(
        (w.words, w.in_text, w.in_headers, w.outside_text),
        (140, 120, 8, Some(12))
    );
    assert_eq!((w.maths_inline, w.maths_display), (3, 2));
}

#[test]
fn small_helpers() {
    assert_eq!(grouped(4280), "4,280");
    assert_eq!(grouped(999), "999");
    assert_eq!(grouped(1_234_567), "1,234,567");
    assert_eq!(read_minutes(0), 0);
    assert_eq!(read_minutes(4280), 19);
    assert_eq!(with_numbers("\u{1}p:a,b\u{1}", &HashMap::new()), "?, ?");
}

#[test]
fn latex_align_and_text_with_multibyte_utf8_never_panic() {
    let main = "\\begin{document}\n\\section{Part e – Solution \\—}\n\\begin{align}\n  𝑇 &= 1 + \u{200B} \\text{中文} \\\\\n  y &= 2\n\\end{align}\n\\end{document}\n";
    let i = scan_files("main.tex", &[("main.tex", main)]);
    assert_eq!(i.equations.len(), 2);
}

/// panels-27: each run of the tool is a line in a file.
#[cfg(unix)]
#[gpui_kit::test]
#[allow(clippy::unwrap_used, reason = "a test")]
fn one_texcount_at_a_time_and_none_for_the_same_files(cx: &mut gpui_kit::TestAppContext) {
    use super::{InsightsPanel, Request, Toolchain};
    use gpui_kit::AppContext as _;
    use std::os::unix::fs::PermissionsExt as _;
    use std::sync::Arc;

    cx.executor().allow_parking();
    let dir = tempfile::tempdir().unwrap();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let (root, bin) = (base.join("p"), base.join("bin"));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(root.join("main.tex"), "One.\n").unwrap();
    let (log, tool) = (base.join("runs"), bin.join("texcount"));
    std::fs::write(
        &tool,
        format!("#!/bin/sh\necho run >> '{}'\n", log.display()),
    )
    .unwrap();
    std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
    let paths = spectrum_core::AppPaths::new(base.join("d"), base.join("l"), base.join("s"));
    let manifest = spectrum_compile::EngineManifest::bundled().unwrap();
    let engines = spectrum_compile::Engines::new(&paths, None, bin.into(), &manifest);
    let tools = Arc::new(Toolchain::new(engines, &base));
    let request = |words: &str| Request {
        doc: "main.tex".into(),
        files: HashSet::from(["main.tex".into()]),
        open: HashMap::from([("main.tex".into(), words.to_owned())]),
        dirty: true,
        tools: Some(tools.clone()),
        typst_version: None,
    };
    let runs = || {
        std::fs::read_to_string(&log)
            .unwrap_or_default()
            .lines()
            .count()
    };
    let panel = cx.new(|cx| InsightsPanel::new(root.clone(), base.join("cache"), cx));
    let settle = |cx: &mut gpui_kit::TestAppContext| {
        for _ in 0..500 {
            cx.run_until_parked();
            if !panel.read_with(cx, |p, _| p.is_busy()) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("still counting");
    };
    // three pauses, none of them a save: the later two while the first counts
    panel.update(cx, |p, cx| {
        p.refresh(request("One two."), cx);
        p.refresh(request("One two three."), cx);
        assert!(p.next.is_some(), "a second one started beside the first");
        p.refresh(request("\\section{Last}\nWords.\n"), cx);
    });
    settle(cx);
    assert_eq!(runs(), 1, "the saved file is the same");
    let headings = panel.read_with(cx, |p, _| p.report().unwrap().insights.headings.len());
    assert_eq!(headings, 1, "the latest text is what shows");
    panel.update(cx, |p, cx| p.refresh(request("Still not saved."), cx));
    settle(cx);
    assert_eq!(runs(), 1, "asked again about the same files");
    // saved
    std::fs::write(root.join("main.tex"), "One two three.\n").unwrap();
    panel.update(cx, |p, cx| p.refresh(request("One two three."), cx));
    settle(cx);
    assert_eq!(runs(), 2);
    // Refresh asks again
    panel.update(cx, super::InsightsPanel::refresh_pressed);
    panel.update(cx, |p, cx| p.refresh(request("One two three."), cx));
    settle(cx);
    assert_eq!(runs(), 3);
}

/// panels-27: Typst had no limit of its own.
#[cfg(unix)]
#[test]
fn a_tool_that_hangs_is_stopped() {
    let mut sleep = std::process::Command::new("/bin/sleep");
    let began = std::time::Instant::now();
    let limit = std::time::Duration::from_millis(100);
    let ended = super::counts::run_limited(sleep.arg("30"), None, limit);
    assert_eq!(ended.err(), Some(super::Why::TimedOut));
    assert!(began.elapsed() < std::time::Duration::from_secs(10));
}
