//! 2.8's `convert-tidy.test.js`, the parts with no model or compile: the answer's form, the checks of 9.4
//! (the formatting check against answers a real model gave in the tidy benchmark), a region in its file, and
//! the skill's prompt. The run itself is `tests/tidy.rs`.

use super::*;

const ORIGINAL: &str = "\\begin{titlepage}
  \\centering
  \\vspace*{30mm}
  {\\LARGE\\bfseries Rooftop solar output across a Melbourne year\\par}
  \\vspace{12mm}
  {\\Large Your Name\\par}
  \\vfill
  School of Engineering\\par
  Your University
\\end{titlepage}";
const CONVERTED: &str = "#page(numbering: none)[
  #align(center)[
    #v(30mm) #text(size: 17pt, weight: \"bold\")[Rooftop solar output across a Melbourne year] \\
    #v(12mm) #text(size: 14pt)[Your Name] \\
    #v(1fr) School of Engineering \\
    Your University
  ]
]";
const GOOD: &str = "#page(numbering: none)[
  #align(center)[
    #v(30mm)
    #text(size: 17pt, weight: \"bold\")[Rooftop solar output across a Melbourne year]
    #v(12mm)
    #text(size: 14pt)[Your Name]
    #v(1fr)
    School of Engineering \\
    Your University
  ]
]";

fn block(text: &str, id: &str) -> String {
    format!("<<<REPLACE {id}\n{text}\n>>>")
}

fn fault(answer: &str) -> String {
    match read_answer(answer, "r1") {
        Answer::Fault(f) => f,
        other => panic!("not a fault: {other:?}"),
    }
}

#[test]
fn the_answer_is_one_replace_block_for_the_region_or_skip_and_nothing_else() {
    assert_eq!(
        read_answer(&block(GOOD, "r1"), "r1"),
        Answer::Text(GOOD.into())
    );
    assert_eq!(read_answer("  SKIP r1\n", "r1"), Answer::Skip);
    assert!(
        fault(&format!("Sure:\n```typst\n{GOOD}\n```"))
            .ends_with("exactly one <<<REPLACE r1 ... >>> block, or SKIP r1. You gave 0.")
    );
    assert!(
        fault(&format!("{}\n{}", block(GOOD, "r1"), block(GOOD, "r1"))).ends_with("You gave 2.")
    );
    assert!(fault(&format!("```\n{}\n```", block(GOOD, "r1"))).contains("nothing before or after"));
    assert_eq!(
        fault(&block(GOOD, "r2")),
        "The block must be for r1, not r2."
    );
    assert_eq!(fault("SKIP r2"), "The answer must be for r1, not r2.");
    assert!(
        fault(&block(
            &format!("// spectrum:region r1 start kind=titlepage\n{GOOD}"),
            "r1"
        ))
        .contains("marker")
    );
}

fn ok(after: &str, before: &str, to: Target, original: &str) -> Option<String> {
    check_replacement(before, after, to, original, None)
}

fn typst(after: &str) -> String {
    ok(after, CONVERTED, Target::Typst, ORIGINAL).unwrap_or_default()
}

#[test]
fn the_checks_of_9_4_words_labels_references_maths_settings_and_length() {
    assert_eq!(
        ok(GOOD, CONVERTED, Target::Typst, ORIGINAL),
        None,
        "layout may change"
    );
    assert!(
        typst(&GOOD.replace("    School of Engineering \\\n", "")).starts_with("The words changed")
    );
    assert!(
        typst(&GOOD.replace("Your Name", "Your Name, PhD")).starts_with("The words changed"),
        "a word the original lacks"
    );
    assert!(
        typst(&format!("#import \"@preview/showybox:2.0.4\"\n{GOOD}"))
            .contains("Do not add #import")
    );
    assert!(typst(&format!("#set text(red)\n{GOOD}")).contains("#set"));
    assert!(typst(&format!("#show: it => it\n{GOOD}")).contains("#show"));
    assert!(typst(&format!("{GOOD}\n// {}", "padding ".repeat(200))).contains("too long"));
    let para = "As @sec:a shows, $x^2 + 1$ grows. <para>";
    let p = |after: &str| ok(after, para, Target::Typst, "").unwrap_or_default();
    assert_eq!(
        ok(
            "As @sec:a shows,\n$x^2  + 1$ grows. <para>",
            para,
            Target::Typst,
            ""
        ),
        None
    );
    assert!(p("As shows, $x^2 + 1$ grows. <para>").contains("reference or citation"));
    assert!(p("As @sec:a shows, $x^2 + 1$ grows.").contains("labels"));
    assert!(p("As @sec:a shows, $x^3 + 1$ grows. <para>").contains("maths"));
    // a show rule the region already had may stay
    let long =
        "#[\n  #show figure: set block(breakable: true)\n  #figure(table(columns: 1, [a b]))\n]";
    assert_eq!(
        ok(&long.replace("[a b]", "[a\nb]"), long, Target::Typst, ""),
        None
    );
    // LaTeX: \usepackage, and the words line by line
    let tex = "\\begin{titlepage}\n  \\centering\n  \\vspace*{30mm}\n  {\\LARGE\\bfseries Field notes\\par}\n\\end{titlepage}";
    let l =
        |after: &str, original: &str| ok(after, tex, Target::Latex, original).unwrap_or_default();
    assert!(l(&tex.replace("Field notes", "Field"), "#title()").contains("words"));
    assert!(l(&format!("\\usepackage{{xcolor}}\n{tex}"), "").contains("\\usepackage"));
    assert!(l(&tex.replace("{30mm}", "{30mm} \\label{x}"), "").contains("labels"));
}

#[test]
fn a_word_the_converter_lost_may_come_back_if_the_original_has_it() {
    let original = "Hold \\fbox{Reset} for five seconds, then release it.";
    let converted = "Hold for five seconds, then release it.";
    let c = |after: &str| ok(after, converted, Target::Typst, original);
    assert_eq!(
        c("Hold #box(stroke: 0.5pt, inset: 2pt)[Reset] for five seconds, then release it."),
        None
    );
    assert!(
        c("Hold #box[Restart] for five seconds, then release it.")
            .unwrap()
            .contains("words changed")
    );
    assert!(
        c("Hold [Reset] [Reset] for five seconds, then release it.")
            .unwrap()
            .contains("words changed"),
        "only as often as the original has it"
    );
    assert!(
        c("Hold for five seconds.")
            .unwrap()
            .contains("words changed")
    );
}

#[derive(serde::Deserialize)]
struct Bench {
    id: String,
    kind: String,
    direction: String,
    original: String,
    converted: String,
}

fn bench() -> Vec<Bench> {
    serde_json::from_str(include_str!("../../tests/fixtures/tidy-bench.json")).unwrap()
}

fn check(id: &str, answer: &str) -> Option<String> {
    let all = bench();
    let r = all.iter().find(|r| r.id == id).unwrap();
    let to = if r.direction == "latex-to-typst" {
        Target::Typst
    } else {
        Target::Latex
    };
    check_replacement(&r.converted, answer, to, &r.original, Some(&r.kind))
}

fn converted(id: &str) -> String {
    bench().into_iter().find(|r| r.id == id).unwrap().converted
}

#[test]
fn the_formatting_check_keeps_every_format_and_adds_one_only_as_the_original_has_it() {
    let said = |id: &str, answer: &str| check(id, answer).unwrap_or_default();
    // the whole sentence highlighted, not drain valve
    assert!(said(
        "l2t-unknown-command-4",
        "Check the #highlight[drain valve] before each run, and close it again #highlight(fill: yellow)[afterwards]."
    )
    .starts_with("The formatting changed (“afterwards” got highlight that the ORIGINAL does not have): keep every format"));
    assert!(said(
        "l2t-unknown-command-4",
        "#highlight(fill: yellow)[Check the drain valve before each run, and close it again afterwards.]"
    )
    .starts_with("The formatting changed"));
    // \textbf{not yet} made an \fbox, the bold of main valve dropped
    assert!(
        said(
            "t2l-unknown-command-1",
            "The east abutment is \\fbox{not yet} signed off by the council engineer."
        )
        .contains("“not” lost its bold")
    );
    assert!(
        said(
            "t2l-unknown-command-3",
            "Turn the main valve a quarter turn before you open the tap."
        )
        .contains("“valve” lost its bold")
    );
    // the right-aligned names wrapped in flushleft
    let flushleft = "\\begin{titlepage}\n  \\raggedleft\n  \\vspace*{40mm}\n  {\\Huge\\bfseries Field trip report\\par}\n  \\vspace{10mm}\n  \\begin{flushleft}\n  \\begin{tabular}[t]{@{}l@{}}\n    \\textbf{Student}\\\\\n    Jack Wilson\n  \\end{tabular}\\hspace{1em}\n  \\begin{tabular}[t]{@{}r@{}}\n    \\textbf{Teacher}\\\\\n    Ms Ana Lopez\n  \\end{tabular}\n  \\end{flushleft}\n  \\par\n  \\vfill\n  Year 11 Geography\\par\n\\end{titlepage}";
    assert!(said("t2l-titlepage-4", flushleft).contains("“Teacher” lost its right alignment"));
    assert!(
        said(
            "t2l-titlepage-2",
            &converted("t2l-titlepage-2").replace("{\\large Faculty", "{Faculty")
        )
        .contains("“Engineering” lost its size")
    );

    // good answers stay good: a drop cap, and a minipage's \raggedright the converter had centred
    assert_eq!(
        check(
            "l2t-unknown-command-10",
            "#text(size: 1.4em)[T]he survey began in March, when the creek was at its lowest for ten years."
        ),
        None
    );
    let grid = "#page(numbering: none)[\n  #align(center)[\n    #v(30mm)\n    #text(size: 17pt, weight: \"bold\")[Battery storage for a small dairy farm]\n    #v(20mm)\n    #grid(\n      columns: (1fr, 1fr),\n      align(left)[*Author* \\ Liam O'Connor],\n      align(right)[*Supervisor* \\ Prof.~Aiko Tanaka],\n    )\n    #v(1fr)\n    #text(size: 12pt)[Faculty of Engineering]\n  ]\n]";
    assert_eq!(check("l2t-titlepage-3", grid), None);
    assert!(
        said("l2t-titlepage-3", &grid.replace("*Author*", "Author"))
            .contains("“Author” lost its bold")
    );
    // \raggedleft is right, so left is no fix for the centring
    let survey = converted("l2t-titlepage-5");
    assert_eq!(
        check(
            "l2t-titlepage-5",
            &survey.replace("align(center)", "align(right)")
        ),
        None
    );
    assert!(
        said(
            "l2t-titlepage-5",
            &survey.replace("align(center)", "align(left)")
        )
        .contains("lost its centring")
    );
    // alignment counts on title pages only; colour, as \fcolorbox and \textcolor set it, both ways
    assert_eq!(
        check(
            "t2l-cv-header-3",
            "\\begin{minipage}[t]{0.6\\linewidth}\n  \\textbf{Mateo Garcia}\n\\end{minipage}\\hfill\n\\begin{minipage}[t]{0.38\\linewidth}\\raggedleft\n  mateo.garcia@example.com\n\\end{minipage}"
        ),
        None
    );
    assert_eq!(
        ok(
            "Pay #highlight(fill: white)[now].",
            "Pay #box(stroke: red, fill: white)[now].",
            Target::Typst,
            "Pay \\fcolorbox{red}{white}{now}."
        ),
        None
    );
    assert!(
        ok(
            "Pay now.",
            "Pay #text(fill: red)[now].",
            Target::Typst,
            "Pay \\textcolor{red}{now}."
        )
        .unwrap()
        .contains("“now” lost its colour")
    );
    assert_eq!(
        ok(
            "Pay {\\color{red} now}.",
            "Pay \\textcolor{red}{now}.",
            Target::Latex,
            "Pay #text(fill: red)[now]."
        ),
        None
    );
}

#[test]
fn a_region_in_its_file_is_found_by_its_markers_and_replaced_between_them_at_their_indent() {
    let text = "a\n  // spectrum:region r1 start kind=titlepage\n  #x\n    #y\n  // spectrum:region r1 end\nb";
    let at = region_at(text, "r1").unwrap();
    assert_eq!(at.text, "#x\n  #y");
    assert_eq!(
        replace_region(text, &at, "#z\n#w"),
        "a\n  // spectrum:region r1 start kind=titlepage\n  #z\n  #w\n  // spectrum:region r1 end\nb"
    );
    assert_eq!(region_at(text, "r10"), None);
    assert_eq!(
        comment_above(text, &at, "// TODO(spectrum): check"),
        "a\n  // TODO(spectrum): check\n  // spectrum:region r1 start kind=titlepage\n  #x\n    #y\n  // spectrum:region r1 end\nb"
    );
    let tex = "% spectrum:region r2 start kind=cv-header\nName\n% spectrum:region r2 end";
    assert_eq!(region_at(tex, "r2").unwrap().text, "Name");
}

#[test]
fn the_system_message_is_the_checklist_and_the_one_rule_card_for_the_region() {
    let skill = TidySkill::parse(include_str!(
        "../../../../../skills/spectrum-convert-tidy/SKILL.md"
    ));
    let system = skill.system_message("titlepage", Target::Typst).unwrap();
    assert!(system.contains("Every label, such as <fig:x>"), "{system}");
    assert!(system.contains("Start with #page(numbering: none)["));
    assert!(
        !system.contains("cv-header") && !system.contains("#grid"),
        "no other card"
    );
    assert!(
        skill
            .system_message("cv-header", Target::Latex)
            .unwrap()
            .contains("minipage")
    );
    assert!(
        skill
            .system_message("unknown-command", Target::Latex)
            .unwrap()
            .contains("#let")
    );
    assert_eq!(skill.system_message("no-such-kind", Target::Typst), None);
    let region = Region {
        id: "r1".into(),
        kind: "titlepage".into(),
        file: "main.typ".into(),
        from: "main.tex:12".into(),
        original: ORIGINAL.into(),
    };
    let user = user_message(
        &region,
        CONVERTED,
        Target::Typst,
        Some("The labels changed."),
    );
    assert!(user.starts_with("Your last answer was not used: The labels changed. Try again.\n\nRegion r1, kind titlepage."));
    assert!(user.contains(&format!("ORIGINAL (LaTeX):\n{ORIGINAL}")));
    assert!(user.ends_with("<<<REPLACE r1\nthe new text\n>>>\nor the line: SKIP r1"));
}

#[test]
fn the_run_is_undone_only_when_its_checks_come_out_worse_and_says_what_it_did() {
    let good = Checks {
        ok: true,
        compiles: true,
        ..Checks::default()
    };
    assert!(worse(
        &good,
        &Checks {
            ok: false,
            ..good.clone()
        }
    ));
    assert!(worse(
        &good,
        &Checks {
            compiles: false,
            ..good.clone()
        }
    ));
    assert!(!worse(
        &Checks {
            ok: false,
            ..good.clone()
        },
        &Checks {
            ok: false,
            ..good.clone()
        }
    ));
    let region = |result| TidiedRegion {
        id: "r1".into(),
        kind: "titlepage".into(),
        file: "main.typ".into(),
        result,
        answers: 1,
        fault: None,
    };
    let tidy = Tidy {
        regions: vec![
            region(TidyResult::Replaced),
            region(TidyResult::Skipped),
            region(TidyResult::Kept),
        ],
        left: 2,
        changes: Vec::new(),
        error: Some("The model didn’t answer within two minutes.".into()),
    };
    assert_eq!(
        tidy.summary(),
        "The AI model tidied 1 of 3 flagged parts; 2 stay as converted, with a TODO comment, and 2 more were left for another time. It stopped: The model didn’t answer within two minutes."
    );
}

/// convert-b-01, from the 3.1 audit: numbers, Chinese, pictures and addresses are content too.
#[test]
fn an_answer_that_changes_numbers_chinese_pictures_or_addresses_is_refused() {
    let passed: Vec<&str> = [
        (
            "a number changed",
            "#table(columns: 2, [Year], [Sales], [2020], [1045.2])",
            "#table(columns: 2, [Year], [Sales], [2020], [9999])",
            Target::Typst,
        ),
        (
            "Chinese dropped",
            "#align(center)[Title 毕业论文 张三]",
            "#align(center)[Title]",
            Target::Typst,
        ),
        (
            "a picture dropped",
            "\\begin{titlepage}\\includegraphics{logo.png} Title\\end{titlepage}",
            "\\begin{titlepage}Title\\end{titlepage}",
            Target::Latex,
        ),
        (
            "an address changed",
            "See #link(\"https://a.org/x\")[our site] now.",
            "See #link(\"https://b.org/y\")[our site] now.",
            Target::Typst,
        ),
        (
            "text hidden",
            "Hello brave world.",
            "#hide[Hello brave world.]",
            Target::Typst,
        ),
    ]
    .into_iter()
    .filter(|(_, before, after, to)| ok(after, before, *to, "").is_none())
    .map(|(what, ..)| what)
    .collect();
    assert!(passed.is_empty(), "accepted: {passed:?}");
}

#[test]
#[allow(clippy::too_many_lines, reason = "two tables of cases")]
fn what_an_answer_must_keep_beside_its_words_and_what_it_may_still_change() {
    let table = Some("table-layout");
    let typst_table = "#figure(table(columns: 2, [Year], [Sales], [2020], [1045.2], [2021], [-33]), caption: [Sales by year]) <tab:sales>";
    let latex_table = "\\begin{table}\n\\centering\n\\begin{tabular}{|l|p{3cm}|}\n\\hline\nDone & Yes \\\\\n\\hline\nPaid 2020 & No \\\\\n\\hline\n\\end{tabular}\n\\caption{Where 张三 is up to}\n\\end{table}";
    let accepted: Vec<&str> = [
        (
            "a minus sign dropped",
            typst_table,
            typst_table.replace("[-33]", "[33]"),
            Target::Typst,
            table,
        ),
        (
            "a row of numbers dropped",
            typst_table,
            typst_table.replace(", [2021], [-33]", ""),
            Target::Typst,
            table,
        ),
        (
            "two cells swapped",
            typst_table,
            typst_table.replace("[2020], [1045.2], [2021]", "[2021], [1045.2], [2020]"),
            Target::Typst,
            table,
        ),
        (
            "yes and no swapped",
            latex_table,
            latex_table
                .replace("Yes", "Maybe")
                .replace("No", "Yes")
                .replace("Maybe", "No"),
            Target::Latex,
            table,
        ),
        (
            "a number changed in LaTeX",
            latex_table,
            latex_table.replace("2020", "2021"),
            Target::Latex,
            table,
        ),
        (
            "Chinese dropped in LaTeX",
            latex_table,
            latex_table.replace("张三 ", ""),
            Target::Latex,
            table,
        ),
        (
            "a sum and a date changed",
            "Pay 100 dollars by 3 May.",
            "Pay 900 dollars by 5 May.".into(),
            Target::Typst,
            None,
        ),
        (
            "a picture dropped in Typst",
            "#align(center)[#image(\"/img/logo.png\", width: 3cm) Title]",
            "#align(center)[Title]".into(),
            Target::Typst,
            None,
        ),
        (
            "another picture",
            "\\includegraphics[width=3cm]{logo.png} Title",
            "\\includegraphics[width=3cm]{other.png} Title".into(),
            Target::Latex,
            None,
        ),
        (
            "code dropped",
            "Run `make install` now.",
            "Run now.".into(),
            Target::Typst,
            None,
        ),
        (
            "code changed",
            "Run \\texttt{make install} now.",
            "Run \\texttt{make uninstall} now.".into(),
            Target::Latex,
            None,
        ),
        (
            "verbatim code dropped",
            "Run \\verb|a_b %x| now.",
            "Run now.".into(),
            Target::Latex,
            None,
        ),
        (
            "a bare address dropped",
            "See https://a.org/x for more.",
            "See for more.".into(),
            Target::Typst,
            None,
        ),
        (
            "an address changed in LaTeX",
            "See \\href{https://a.org/x}{our site} now.",
            "See \\href{https://b.org/y}{our site} now.".into(),
            Target::Latex,
            None,
        ),
        (
            "an address in a comment",
            "See #link(\"https://a.org/x\")[our site] now.",
            "See /* #link(\"https://a.org/x\") */ our site now.".into(),
            Target::Typst,
            None,
        ),
        (
            "a Chinese label dropped",
            "= 结果 <图一>",
            "= 结果".into(),
            Target::Typst,
            None,
        ),
        (
            "a Chinese citation dropped",
            "见 @王2020 的结果。",
            "见 的结果。".into(),
            Target::Typst,
            None,
        ),
        (
            "Japanese dropped",
            "Title 卒業論文 やまだ タロウ",
            "Title 卒業論文 タロウ".into(),
            Target::Typst,
            None,
        ),
        (
            "text in a false branch",
            "Hello brave world.",
            "\\iffalse Hello brave world.\\fi".into(),
            Target::Latex,
            None,
        ),
        (
            "text in a box never printed",
            "Hello brave world.",
            "\\setbox0=\\hbox{Hello brave world.}".into(),
            Target::Latex,
            None,
        ),
        (
            "text as space",
            "Hello brave world.",
            "\\phantom{Hello brave world.}".into(),
            Target::Latex,
            None,
        ),
    ]
    .into_iter()
    .filter(|(_, before, after, to, kind)| {
        check_replacement(before, after, *to, "", *kind).is_none()
    })
    .map(|(what, ..)| what)
    .collect();
    assert!(accepted.is_empty(), "accepted: {accepted:?}");

    // layout may change as before: a table's rules, header and column widths, a caption's place, a picture's
    // size, and a Chinese title page's lines and sizes
    let refused: Vec<(&str, String)> = [
        (
            "a Typst table's rules and header",
            typst_table,
            "#figure(\n  table(\n    columns: (1fr, 2fr),\n    stroke: none,\n    table.hline(stroke: 0.08em),\n    table.header([Year], [Sales]),\n    table.hline(stroke: 0.05em),\n    [2020], [1045.2],\n    [2021], [-33],\n    table.hline(stroke: 0.08em),\n  ),\n  caption: [Sales by year],\n) <tab:sales>",
            "",
            Target::Typst,
            table,
        ),
        (
            "a LaTeX table's rules, widths and caption",
            latex_table,
            "\\begin{table}\n\\centering\n\\caption{Where 张三 is up to}\n\\begin{tabular}{lp{0.4\\linewidth}}\n\\toprule\nDone & Yes \\\\\n\\midrule\nPaid 2020 & No \\\\\n\\bottomrule\n\\end{tabular}\n\\end{table}",
            "",
            Target::Latex,
            table,
        ),
        (
            "a picture's size",
            "#align(center)[#image(\"/img/logo.png\", width: 3cm) Title]",
            "#align(center)[\n  #image(\"/img/logo.png\", width: 20%)\n  Title\n]",
            "",
            Target::Typst,
            None,
        ),
        (
            "a LaTeX picture's size",
            "\\includegraphics[width=3cm]{logo.png} Title",
            "\\includegraphics[width=0.2\\textwidth]{logo.png}\\par Title",
            "",
            Target::Latex,
            None,
        ),
        (
            "a Chinese title page",
            "#align(center)[毕业论文 \\ 张三 \\ 2026 年 5 月 https://a.org/x]",
            "#page(numbering: none)[\n  #align(center)[\n    #v(30mm)\n    #text(size: 17pt, weight: \"bold\")[毕业论文]\n    #v(12mm)\n    张三 \\\n    2026 年 5 月\n    #v(1fr)\n    https://a.org/x\n  ]\n]",
            "\\begin{titlepage}\\centering\\vspace*{30mm}{\\LARGE\\bfseries 毕业论文\\par}\\vspace{12mm}张三\\par 2026 年 5 月\\vfill\\url{https://a.org/x}\\end{titlepage}",
            Target::Typst,
            Some("titlepage"),
        ),
    ]
    .into_iter()
    .filter_map(|(what, before, after, original, to, kind)| {
        Some((what, check_replacement(before, after, to, original, kind)?))
    })
    .collect();
    assert!(refused.is_empty(), "refused: {refused:?}");
    // and the formatting check sees Chinese words and numbers too
    assert!(
        ok("毕业论文 2026", "*毕业论文* 2026", Target::Typst, "")
            .unwrap()
            .contains("lost its bold")
    );
}
