use super::*;

fn list(tags: &[&str]) -> Vec<String> {
    tags.iter().map(|t| (*t).to_owned()).collect()
}

fn no_vote(_: &[String], _: &[String]) -> Option<VoteAnswer> {
    None
}

#[test]
fn tags_from_babel_names_and_bcp47() {
    assert_eq!(language_tag("french", "").as_deref(), Some("fr"));
    assert_eq!(language_tag("british", "").as_deref(), Some("en-GB"));
    assert_eq!(language_tag("zh-Hant", "").as_deref(), Some("zh-TW"));
    assert_eq!(language_tag("zh", "hk").as_deref(), Some("zh-TW"));
    assert_eq!(language_tag("zh_CN", "").as_deref(), Some("zh-CN"));
    assert_eq!(language_tag("en", "au").as_deref(), Some("en-AU"));
    assert_eq!(language_tag("fr-CA", "").as_deref(), Some("fr"));
    assert_eq!(language_tag("xx-YY", "").as_deref(), Some("xx-YY"));
    assert_eq!(language_tag("not a tag", ""), None);
}

#[test]
fn latex_markup_babel_polyglossia_and_comments() {
    let tex = "\\usepackage[french,main=british]{babel}\n% \\selectlanguage{german}\n\
               Hello \\foreignlanguage{french}{bonjour} and \\textgerman{Guten Tag}.\n\
               \\begin{otherlanguage}{spanish}Hola \\textfrench{oui} amigo\\end{otherlanguage}\n";
    let m = language_markup(tex, DocKind::Latex);
    assert_eq!(m.main.as_deref(), Some("en-GB"));
    let got: Vec<(&str, &str)> = m
        .ranges
        .iter()
        .map(|r| (&tex[r.range.clone()], r.lang.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("bonjour", "fr"),
            ("Guten Tag", "de"),
            ("Hola \\textfrench{", "es"),
            ("oui", "fr"),
            ("} amigo", "es")
        ]
    );
}

#[test]
fn select_language_holds_until_the_next() {
    let tex = "\\setmainlanguage[variant=australian]{english}\nA\\selectlanguage{german}B\\selectlanguage{french}C";
    let m = language_markup(tex, DocKind::Latex);
    assert_eq!(m.main.as_deref(), Some("en-AU"));
    let langs: Vec<(&str, &str)> = m
        .ranges
        .iter()
        .map(|r| (&tex[r.range.clone()], r.lang.as_str()))
        .collect();
    assert_eq!(langs, [("B", "de"), ("C", "fr")]);
}

#[test]
fn typst_and_markdown_markup() {
    let typ = "#set text(lang: \"de\")\nHallo #text(lang: \"zh\", region: \"tw\")[繁體] Welt";
    let m = language_markup(typ, DocKind::Typst);
    assert_eq!(m.main.as_deref(), Some("de"));
    assert_eq!(&typ[m.ranges[0].range.clone()], "繁體");
    assert_eq!(m.ranges[0].lang, "zh-TW");

    let md =
        "---\ntitle: x\nlang: fr\n---\nSee [ciao]{lang=it}.\n\n::: {lang=de}\nHallo\n:::\nend\n";
    let m = language_markup(md, DocKind::Markdown);
    assert_eq!(m.main.as_deref(), Some("fr"));
    assert_eq!(&md[m.ranges[0].range.clone()], "ciao");
    assert_eq!(m.ranges[0].lang, "it");
    assert_eq!(&md[m.ranges[1].range.clone()], "Hallo\n");
    assert_eq!(m.ranges[1].lang, "de");
}

#[test]
fn pieces_cut_at_paragraphs_and_markup() {
    let prose = "One two.\n\nThree four five.\n \n123";
    let ranges = [Marked {
        range: 10..15,
        lang: "fr".into(),
    }];
    let pieces = prose_pieces(prose, &ranges);
    let got: Vec<(&str, Option<&str>)> = pieces
        .iter()
        .map(|p| (&prose[p.range.clone()], p.lang.as_deref()))
        .collect();
    assert_eq!(
        got,
        [
            ("One two.\n", None),
            ("Three", Some("fr")),
            (" four five.\n", None),
            (" \n123", None)
        ]
    );
}

#[test]
fn script_decides_then_variants_follow_the_list() {
    let d = Detector::new();
    let langs = list(&["en-AU", "ru", "zh-TW", "zh-CN", "ja"]);
    let v = |t: &str| d.verdict(t, &langs, None, None, &mut no_vote);
    assert_eq!(v("Привет, как дела?"), Verdict::Lang("ru".into()));
    assert_eq!(v("The colour of money."), Verdict::Lang("en-AU".into()));
    assert_eq!(v("這個問題很難說"), Verdict::Lang("zh-TW".into()));
    assert_eq!(v("这个问题很难说"), Verdict::Lang("zh-CN".into()));
    assert_eq!(v("これは日本語です"), Verdict::Lang("ja".into()));
    assert_eq!(v("שלום עולם"), Verdict::Unlisted);
    assert_eq!(v("12 34"), Verdict::Undecided);
    // two English variants: the main language's, else the first listed
    let en = list(&["en-AU", "en-GB"]);
    assert_eq!(
        d.verdict("Some words", &en, Some("en-GB"), None, &mut no_vote),
        Verdict::Lang("en-GB".into())
    );
    // markup names a variant not listed: the listed one of its base
    assert_eq!(
        d.verdict("x", &en, None, Some("en-US"), &mut no_vote),
        Verdict::Lang("en-AU".into())
    );
    assert_eq!(
        d.verdict("x", &en, None, Some("fr"), &mut no_vote),
        Verdict::Unlisted
    );
}

#[test]
fn dictionaries_vote_between_languages_of_one_script() {
    let d = Detector::new();
    let langs = list(&["en-AU", "fr", "de"]);
    let mut asked = 0;
    let mut vote = |words: &[String], candidates: &[String]| {
        asked += 1;
        assert_eq!(candidates, ["en-AU", "fr", "de"]);
        let n = words.len();
        Some(VoteAnswer {
            words: n,
            accepted: HashMap::from([("fr".into(), n), ("en-AU".into(), 1), ("de".into(), 0)]),
            missing: Vec::new(),
        })
    };
    let text = "Le chat est sur la table avec le chien";
    assert_eq!(
        d.verdict(text, &langs, None, None, &mut vote),
        Verdict::Lang("fr".into())
    );
    // final verdicts are cached
    assert_eq!(
        d.verdict(text, &langs, None, None, &mut vote),
        Verdict::Lang("fr".into())
    );
    assert_eq!(asked, 1);
    // a close vote can't decide
    let mut close = |words: &[String], _: &[String]| {
        Some(VoteAnswer {
            words: words.len(),
            accepted: HashMap::from([("fr".into(), 5), ("en-AU".into(), 4)]),
            missing: Vec::new(),
        })
    };
    assert_eq!(
        d.verdict(
            "one two three four five six seven eight",
            &langs,
            None,
            None,
            &mut close
        ),
        Verdict::Undecided
    );
}

#[test]
fn undecided_pieces_inherit_and_runs_come_out_by_language() {
    let verdicts = [
        Verdict::Undecided,
        Verdict::Lang("fr".into()),
        Verdict::Undecided,
        Verdict::Unlisted,
        Verdict::Undecided,
    ];
    assert_eq!(resolve(&verdicts, "en-AU"), ["en-AU", "fr", "fr", "", "fr"]);

    let d = Detector::new();
    let tex = "\\begin{document}\nThe colour.\n\n\\foreignlanguage{french}{Le chat noir.}\n\n這個問題\n\\end{document}";
    let runs = d.runs(
        tex,
        DocKind::Latex,
        &list(&["en-AU", "fr", "zh-TW"]),
        &mut no_vote,
    );
    assert_eq!(runs.languages(), ["en-AU", "fr", "zh-TW"]);
    let fr = runs.runs_of("fr");
    assert_eq!(&tex[fr[0].clone()], "Le chat noir.");
}

#[test]
fn the_merged_tables_keep_both_versions_characters() {
    // 雇 is written in Traditional text too
    assert_eq!(
        stray_simplified("這位雇主發現問題"),
        Vec::<std::ops::Range<usize>>::new()
    );
    // 祕 and 陞 only in 1.1.9, 舖 and 遶 only in 1.4.2
    assert_eq!(chinese_forms("祕陞舖遶"), (0, 4));
}

#[test]
fn stray_simplified_characters_in_traditional_text() {
    // 這 and 個 are Traditional; 发 is Simplified only
    let text = "這個問題发生了";
    let stray = stray_simplified(text);
    assert_eq!(
        stray.iter().map(|r| &text[r.clone()]).collect::<Vec<_>>(),
        ["发"]
    );
    assert!(traditional_of("发").contains(&"發".to_owned()));
    assert_eq!(traditional_of("這"), Vec::<String>::new());
    // mostly Simplified text has none
    assert_eq!(
        stray_simplified("这个问题发生了"),
        Vec::<Range<usize>>::new()
    );
    assert_eq!(script_of("Привет"), Some("Cyrillic"));
    assert_eq!(script_of("hello"), Some("Latin"));
}
