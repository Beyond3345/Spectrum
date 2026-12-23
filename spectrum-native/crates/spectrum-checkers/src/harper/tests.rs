use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use super::*;

fn dictionaries() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../dictionaries")
}

fn check(
    checker: &GrammarChecker,
    text: &str,
    kind: DocKind,
    options: &GrammarOptions,
) -> GrammarReport {
    checker.check(text, kind, options, &[], &AtomicBool::new(false))
}

#[test]
fn lazy_until_the_first_check() {
    let checker = GrammarChecker::new(Some(&dictionaries()));
    assert!(!checker.is_started());
    let report = check(
        &checker,
        "This is a apple.",
        DocKind::Plain,
        &GrammarOptions::default(),
    );
    assert!(checker.is_started());
    assert_eq!(
        report
            .lints
            .iter()
            .map(|l| l.rule.as_str())
            .collect::<Vec<_>>(),
        ["AnA"]
    );
}

/// checkers-03, from the 3.1 audit: "p-value" is said "pee", not "ex".
#[test]
fn an_article_before_a_formula_is_left_alone() {
    let checker = GrammarChecker::new(Some(&dictionaries()));
    for text in [
        "We report a $p$-value of 0.05.",
        "This is a $k$-means model.",
        "Take a $2\\times2$ matrix here.",
    ] {
        let tex = format!("\\begin{{document}}\n{text}\n\\end{{document}}");
        let report = check(&checker, &tex, DocKind::Latex, &GrammarOptions::default());
        assert!(
            report.lints.iter().all(|l| l.rule != "AnA"),
            "{text} {:?}",
            report.lints
        );
    }
    for (text, kind) in [
        ("In a \\(d\\)-dimensional space.", DocKind::Latex),
        ("This is a $k$-element set.", DocKind::Typst),
        ("This is a $k$-element set.", DocKind::Markdown),
    ] {
        let report = check(&checker, text, kind, &GrammarOptions::default());
        assert!(report.lints.iter().all(|l| l.rule != "AnA"), "{report:?}");
    }
    // a wrong article before a word is still found, inside markup too
    let text = "This is a \\emph{apple} with $x$.";
    let report = check(&checker, text, DocKind::Latex, &GrammarOptions::default());
    assert!(report.lints.iter().any(|l| l.rule == "AnA"), "{report:?}");
}

#[test]
fn australian_no_oxford_comma_positions_in_the_source() {
    let checker = GrammarChecker::new(Some(&dictionaries()));
    let tex = "\\begin{document}\nThis is a apple. I bought milk, eggs, and bread \\cite{key}. It are \\emph{the the} best.\n\\end{document}";
    let report = check(&checker, tex, DocKind::Latex, &GrammarOptions::default());
    let by_rule: HashMap<&str, &Lint> = report.lints.iter().map(|l| (l.rule.as_str(), l)).collect();
    let an = by_rule["AnA"];
    assert_eq!(&tex[an.range.clone()], "a");
    assert_eq!(an.suggestions[0], Fix::Replace("an".to_owned()));
    assert!(an.fixable);
    assert!(
        by_rule.contains_key("NoOxfordComma"),
        "serial comma flagged"
    );
    assert!(by_rule.contains_key("PronounInflectionBe"), "It are");
    assert!(
        by_rule.contains_key("RepeatedWords"),
        "the the inside \\emph"
    );
    assert!(
        !by_rule.contains_key("SpellCheck"),
        "spelling is left to Hunspell"
    );

    let options = GrammarOptions {
        oxford: OxfordComma::Off,
        ignored_rules: vec!["AnA".to_owned()],
        ..GrammarOptions::default()
    };
    let allowed = check(&checker, tex, DocKind::Latex, &options);
    assert!(
        !allowed
            .lints
            .iter()
            .any(|l| l.rule == "NoOxfordComma" || l.rule == "AnA")
    );
}

#[test]
fn a_span_that_runs_into_markup_is_not_fixable() {
    let checker = GrammarChecker::new(None);
    let tex = "\\begin{document}\nWe saw the \\emph{the} cat.\n\\end{document}";
    let report = check(&checker, tex, DocKind::Latex, &GrammarOptions::default());
    let repeated = report
        .lints
        .iter()
        .find(|l| l.rule == "RepeatedWords")
        .unwrap();
    assert!(tex[repeated.range.clone()].contains("\\emph"));
    assert!(!repeated.fixable);
}

#[test]
fn each_dialect_and_the_serial_comma_in_each() {
    let checker = GrammarChecker::new(Some(&dictionaries()));
    let text = "Grab the flashlight and change the diaper. Fill the petrol tank. I bought milk, eggs, and bread.";
    let flagged = |dialect, oxford| -> Vec<String> {
        let options = GrammarOptions {
            dialect,
            oxford,
            style: true,
            ..GrammarOptions::default()
        };
        check(&checker, text, DocKind::Plain, &options)
            .lints
            .iter()
            .map(|l| format!("{}:{}", l.rule, &text[l.range.clone()]))
            .collect()
    };
    let au = flagged(Dialect::EnAu, OxfordComma::Avoid);
    assert!(
        au.contains(&"Regionalisms:flashlight".into())
            && au.contains(&"Regionalisms:diaper".into()),
        "{au:?}"
    );
    assert!(!au.contains(&"Regionalisms:petrol".into()));
    let us = flagged(Dialect::EnUs, OxfordComma::Avoid);
    assert!(
        us.contains(&"Regionalisms:petrol".into())
            && !us.contains(&"Regionalisms:flashlight".into()),
        "{us:?}"
    );
    assert!(flagged(Dialect::EnGb, OxfordComma::Avoid).contains(&"Regionalisms:flashlight".into()));
    assert!(flagged(Dialect::EnCa, OxfordComma::Avoid).contains(&"Regionalisms:petrol".into()));
    for dialect in Dialect::ALL {
        assert!(
            flagged(dialect, OxfordComma::Avoid).contains(&"NoOxfordComma:,".into()),
            "{dialect:?}"
        );
        assert!(
            !flagged(dialect, OxfordComma::Off)
                .iter()
                .any(|l| l.starts_with("NoOxfordComma")),
            "{dialect:?}"
        );
        assert!(
            flagged(dialect, OxfordComma::Require)
                .iter()
                .all(|l| !l.starts_with("NoOxfordComma")),
            "{dialect:?}"
        );
    }
}

#[test]
fn inline_chinese_and_emoji_never_error() {
    let checker = GrammarChecker::new(None);
    let text =
        "We measured the 研究結果 carefully 😀 and wrote 日本語の文章 down. This is a apple.";
    let report = check(
        &checker,
        text,
        DocKind::Plain,
        &GrammarOptions {
            style: true,
            ..GrammarOptions::default()
        },
    );
    let rules: Vec<(&str, &str)> = report
        .lints
        .iter()
        .map(|l| (l.rule.as_str(), &text[l.range.clone()]))
        .collect();
    assert_eq!(rules, [("AnA", "a")]);
}

#[test]
fn own_words_and_markdown() {
    let checker = GrammarChecker::new(None);
    let words = vec!["Spectrumish".to_owned()];
    let report = checker.check(
        "# Notes\n\nThis is a apple, see `the the`.",
        DocKind::Markdown,
        &GrammarOptions::default(),
        &words,
        &AtomicBool::new(false),
    );
    assert_eq!(
        report
            .lints
            .iter()
            .map(|l| l.rule.as_str())
            .collect::<Vec<_>>(),
        ["AnA"]
    );
}

#[test]
fn a_long_file_goes_in_parts_at_file_positions_and_cancels_between_them() {
    let paragraph = "This is a apple that the team have measured. We analysed the results, and they was consistent with the model. ";
    let text = vec![paragraph.repeat(2); 600].join("\n\n");
    let checker = GrammarChecker::new(None);
    let whole = check(&checker, &text, DocKind::Plain, &GrammarOptions::default());
    assert!(
        whole.parts > 2 && whole.done == whole.parts && !whole.cancelled(),
        "{} of {}",
        whole.done,
        whole.parts
    );
    let apples: Vec<&Lint> = whole.lints.iter().filter(|l| l.rule == "AnA").collect();
    assert_eq!(apples.len(), 1200);
    let last = apples[apples.len() - 1];
    assert_eq!(&text[last.range.start..last.range.end + 6], "a apple");
    assert!(last.range.start > text.len() - paragraph.len() * 2);

    let stopped = AtomicBool::new(true);
    let none = checker.check(
        &text,
        DocKind::Plain,
        &GrammarOptions::default(),
        &[],
        &stopped,
    );
    assert_eq!(
        (none.done, none.parts, none.lints.len()),
        (0, whole.parts, 0)
    );

    // a fresh linter and new text, so no part is answered from Harper's cache
    let fresh = GrammarChecker::new(None);
    let other = text.replace("apple", "orange");
    let cancel = AtomicBool::new(false);
    let report = std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(5));
            cancel.store(true, Ordering::Relaxed);
        });
        fresh.check(
            &other,
            DocKind::Plain,
            &GrammarOptions::default(),
            &[],
            &cancel,
        )
    });
    assert!(report.cancelled(), "{} of {}", report.done, report.parts);
    let next = check(
        &checker,
        "This is a apple.",
        DocKind::Plain,
        &GrammarOptions::default(),
    );
    assert_eq!(next.lints.len(), 1);
}

/// checkers-01
#[test]
fn a_chinese_word_or_emoji_is_never_offered_for_removal() {
    let checker = GrammarChecker::new(None);
    let mut wrong = Vec::new();
    for text in [
        "We use the model 模型, which is new.",
        "This is great 😀, thanks.",
        "The term 注意力, meaning attention, is common.",
    ] {
        for (kind, text) in [
            (DocKind::Plain, text.to_owned()),
            (
                DocKind::Latex,
                format!("\\begin{{document}}\n{text}\n\\end{{document}}\n"),
            ),
        ] {
            let report = check(&checker, &text, kind, &GrammarOptions::default());
            for l in report.lints {
                let marked = &text[l.range.clone()];
                if !marked.is_ascii() && l.fixable {
                    wrong.push((marked.to_owned(), l.rule, l.suggestions));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
    // a real mistake beside a Chinese word is still found
    let report = check(
        &checker,
        "We read the the paper 模型 today.",
        DocKind::Plain,
        &GrammarOptions::default(),
    );
    assert!(report.lints.iter().any(|l| l.fixable), "{report:?}");
}

/// checkers-09, from the 3.1 audit: a name with accents is no mistake, and the one beside it is still found.
#[test]
fn a_name_with_latex_accents_is_no_mistake() {
    let checker = GrammarChecker::new(Some(&dictionaries()));
    let words =
        "研究 Schr\\\"odinger studied a Erd\\H{o}s graph. Poincar\\'e wrote it. \\'Etienne agreed.";
    let report = check(&checker, words, DocKind::Latex, &GrammarOptions::default());
    assert!(report.lints.is_empty(), "{:?}", report.lints);
    let tex = "研究 As Schr\\\"odinger 😀 says, it are a apple.";
    let report = check(&checker, tex, DocKind::Latex, &GrammarOptions::default());
    let an = report.lints.iter().find(|l| l.rule == "AnA").unwrap();
    assert_eq!(&tex[an.range.start..], "a apple.");
    assert!(an.fixable && report.lints.len() == 2, "{report:?}");
}

/// checkers-15, from the 3.1 audit.
#[test]
fn nothing_is_offered_inside_markdowns_maths_keys_and_raw_latex() {
    let checker = GrammarChecker::new(Some(&dictionaries()));
    for markup in [
        "\\ref{fig:the the}",
        "[@smith2020; @the the]",
        "$a an a the the$",
        "`the the a apple`",
        "[link](the the)",
        "\\begin{align} a an a \\end{align}",
        "\\begin{equation*}\na apple the the\n\\end{equation*}",
    ] {
        let source = format!("研究 😀 This is a apple beside {markup} in the text.");
        let report = check(
            &checker,
            &source,
            DocKind::Markdown,
            &GrammarOptions::default(),
        );
        // the mistake beside it is still found, where it is
        let found: Vec<(&str, &str)> = report
            .lints
            .iter()
            .map(|l| (l.rule.as_str(), &source[l.range.start..]))
            .collect();
        assert_eq!(found.len(), 1, "{markup}: {:?}", report.lints);
        assert!(
            found[0].0 == "AnA" && found[0].1.starts_with("a apple beside"),
            "{markup}: {found:?}"
        );
        assert!(report.lints[0].fixable, "{markup}");
    }
    // a repeat that runs into a link is shown, without a fix that would break it
    let source = "We saw the [the cat](https://a.org/b). It are *a apple*.";
    let report = check(
        &checker,
        source,
        DocKind::Markdown,
        &GrammarOptions::default(),
    );
    let fixable: Vec<(&str, bool)> = report
        .lints
        .iter()
        .map(|l| (l.rule.as_str(), l.fixable))
        .collect();
    assert_eq!(
        fixable,
        [
            ("RepeatedWords", false),
            ("PronounInflectionBe", true),
            ("AnA", true)
        ]
    );
}

/// Headings keep their own rule, and code can start a sentence.
#[test]
fn markdown_headings_and_sentences_that_start_with_code() {
    let checker = GrammarChecker::new(Some(&dictionaries()));
    let source = "## Results of the study\n\nIt works. `run` builds it. $x$ is one. @smith says so. *this* is wrong.\n";
    let report = check(
        &checker,
        source,
        DocKind::Markdown,
        &GrammarOptions::default(),
    );
    let found: Vec<(&str, &str)> = report
        .lints
        .iter()
        .map(|l| (l.rule.as_str(), &source[l.range.clone()]))
        .collect();
    assert_eq!(
        found,
        [
            ("UseTitleCase", "## Results of the study"),
            ("SentenceCapitalization", "this")
        ]
    );
    // which writes the # again
    assert!(report.lints[0].fixable);
    assert_eq!(
        report.lints[0].suggestions,
        [Fix::Replace("## Results of the Study".to_owned())]
    );
}
