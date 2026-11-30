//! 2.8's `smartTyping.check.ts`, case for case, then the brackets and Markdown lists.

use super::*;

/// The text with the cursor at `|` after `f`, or `None` when it doesn't apply.
fn apply(text: &str, f: impl Fn(&Buffer, usize) -> Option<Typed>) -> Option<String> {
    let at = text.find('|').unwrap();
    let buffer = Buffer::from_text(&text.replacen('|', "", 1));
    let typed = f(&buffer, at)?;
    let mut out = buffer.text();
    out.replace_range(typed.range.clone(), &typed.text);
    out.insert(typed.cursor, '|');
    Some(out)
}

fn enter(text: &str) -> Option<String> {
    enter_in(text, Language::Latex)
}
fn enter_in(text: &str, language: Language) -> Option<String> {
    apply(text, |b, at| continue_list(language, b, at))
}
fn typed(text: &str, key: &str) -> Option<String> {
    typed_in(text, key, Language::Latex)
}
fn typed_in(text: &str, key: &str, language: Language) -> Option<String> {
    apply(text, |b, at| paired_input(language, b, at, key))
}
fn back(text: &str) -> Option<String> {
    back_in(text, Language::Latex)
}
fn back_in(text: &str, language: Language) -> Option<String> {
    apply(text, |b, at| delete_pair(language, b, at))
}
fn list(body: &str, env: &str) -> String {
    format!("\\begin{{{env}}}\n{body}\n\\end{{{env}}}")
}
#[allow(clippy::unnecessary_wraps)]
fn s(text: &str) -> Option<String> {
    Some(text.to_owned())
}

#[test]
fn return_carries_a_list_on() {
    let it = |b: &str| list(b, "itemize");
    assert_eq!(
        enter(&it("    \\item First|")),
        Some(it("    \\item First\n    \\item |"))
    );
    assert_eq!(
        enter(&it("    \\item Fir|st")),
        Some(it("    \\item Fir\n    \\item |st"))
    );
    assert_eq!(
        enter(&it("    \\item |")),
        Some(it("    |")),
        "an empty item ends it"
    );
    let d = |b: &str| list(b, "description");
    assert_eq!(enter(&d("    \\item[] |")), Some(d("    |")));
    assert_eq!(
        enter(&d("    \\item[Term] Text|")),
        Some(d("    \\item[Term] Text\n    \\item[|] "))
    );
    let e = |b: &str| list(b, "enumerate");
    assert_eq!(
        enter(&e("    \\item[a)] Text|")),
        Some(e("    \\item[a)] Text\n    \\item |"))
    );
    assert_eq!(enter(&it("    \\item A\n    more text|")), None);
    assert_eq!(enter("\\item Outside|"), None, "only in a list");
    assert_eq!(enter(&it("    \\item A \\begin{tabular}{l}x|")), None);
    assert_eq!(enter(&it("    \\it|em A")), None, "not inside the marker");
    assert_eq!(enter(&it("    \\itemsep|")), None);

    let t = |text: &str| enter_in(text, Language::Typst);
    assert_eq!(t("- one|"), s("- one\n- |"));
    assert_eq!(t("  + one|"), s("  + one\n  + |"));
    assert_eq!(t("9. nine|"), s("9. nine\n10. |"));
    assert_eq!(t("/ Term: one|"), s("/ Term: one\n/ |"));
    assert_eq!(t("- |"), s("|"));
    assert_eq!(t("-one|"), None, "a marker needs its space");
}

#[test]
fn markdown_lists_and_quotes_carry_on() {
    let m = |text: &str| enter_in(text, Language::Markdown);
    assert_eq!(m("- one|"), s("- one\n- |"));
    assert_eq!(m("  * one|"), s("  * one\n  * |"));
    assert_eq!(m("3) three|"), s("3) three\n4) |"));
    assert_eq!(m("1. one|"), s("1. one\n2. |"));
    assert_eq!(m("- [x] done|"), s("- [x] done\n- [ ] |"));
    assert_eq!(m("> quoted|"), s("> quoted\n> |"));
    assert_eq!(m("- |"), s("|"), "an empty item ends the list");
    assert_eq!(m("  - [ ] |"), s("  |"));
    assert_eq!(m("plain|"), None);
    assert_eq!(m("```\n- in code|"), None, "not in a fence");
}

#[test]
fn dollars_pair() {
    assert_eq!(typed("Let |", "$"), s("Let $|$"));
    assert_eq!(typed("Let | be", "$"), s("Let $|$ be"));
    assert_eq!(typed("Let |x", "$"), None);
    assert_eq!(typed("cost \\|", "$"), None);
    assert_eq!(typed("$x|$", "$"), s("$x$|"));
    assert_eq!(typed("Let $|$", "$"), s("Let $$|$$"));
    assert_eq!(typed("\\[ x = |", "$"), None, "not in maths");
    assert_eq!(typed("\\newcommand{\\x}{|}", "$"), None);
    let t = |text: &str| typed_in(text, "$", Language::Typst);
    assert_eq!(t("Let |"), s("Let $|$"));
    assert_eq!(t("$x|$"), s("$x$|"));
    assert_eq!(t("$|$"), s("$$|"), "Typst has no $$, so it steps over");
    assert_eq!(typed_in("Let |", "$", Language::Markdown), None);
}

#[test]
fn delimiters_pair() {
    assert_eq!(typed("Let \\|", "("), s("Let \\(|\\)"));
    assert_eq!(typed("\\|", "["), s("\\[|\\]"));
    assert_eq!(typed("a \\\\|", "["), None, "\\\\[2pt] is a line break");
    assert_eq!(typed("\\|x\\)", "("), s("\\(|x\\)"));
    assert_eq!(typed("\\(x\\) and \\|", "("), s("\\(x\\) and \\(|\\)"));
    assert_eq!(typed("$\\left|", "("), s("$\\left(|\\right)"));
    assert_eq!(typed("$\\bigl|", "["), s("$\\bigl[|\\bigr]"));
    assert_eq!(typed("$\\Biggl|", "|"), s("$\\Biggl||\\Biggr|"));
    assert_eq!(typed("$\\left\\|", "{"), s("$\\left\\{|\\right\\}"));
    assert_eq!(
        typed("$\\left( \\left|\\right)", "("),
        s("$\\left( \\left(|\\right)\\right)")
    );
    assert_eq!(typed("$\\left| x \\right)", "("), s("$\\left(| x \\right)"));
    assert_eq!(typed("$\\leftarrow|", "("), None);
    assert_eq!(typed_in("Let \\|", "(", Language::Typst), None);

    assert_eq!(typed("\\(x\\|\\)", ")"), s("\\(x\\)|"));
    assert_eq!(
        typed("\\left(x\\right|\\right)", ")"),
        s("\\left(x\\right)|")
    );
    assert_eq!(
        typed("\\left\\{x\\right\\|\\right\\}", "}"),
        s("\\left\\{x\\right\\}|")
    );
    assert_eq!(typed("(x|)", ")"), None, "a plain ) is the brackets'");
}

#[test]
fn backspace_takes_an_empty_pair() {
    assert_eq!(back("Let $|$"), s("Let |"));
    assert_eq!(back("$$|$$"), s("$|$"));
    assert_eq!(back("$x$|$y$"), None);
    assert_eq!(back("\\(|\\)"), s("\\|"));
    assert_eq!(back("\\[|\\]"), s("\\|"));
    assert_eq!(back("$\\left(|\\right)"), s("$\\left|"));
    assert_eq!(back("$\\left\\{|\\right\\}"), s("$\\left\\|"));
    assert_eq!(back("\\(x|\\)"), None);
    assert_eq!(back_in("$|$", Language::Typst), s("|"));
}

#[test]
fn brackets_close_themselves() {
    let open = |text: &str, key: &str, language: Option<Language>| {
        apply(text, |b, at| {
            bracket_input(language, b, at, key, &[]).map(|(t, _)| t)
        })
    };
    let latex = Some(Language::Latex);
    assert_eq!(open("f|", "(", latex), s("f(|)"));
    assert_eq!(open("\\frac|", "{", latex), s("\\frac{|}"));
    assert_eq!(open("|x", "(", latex), None, "not before a word");
    assert_eq!(open("a |)", "[", latex), s("a [|])"));
    assert_eq!(open("it|", "'", latex), None, "an apostrophe in writing");
    assert_eq!(open("say |", "\"", latex), None);
    assert_eq!(open("x = |", "\"", Some(Language::Typst)), s("x = \"|\""));
    assert_eq!(open("x = |", "'", None), s("x = '|'"));
    assert_eq!(open("don|", "'", None), None, "not after a word");

    // a closer this editor added steps over itself; one typed by hand doesn't
    let buffer = Buffer::from_text("f()");
    let (step, _) = bracket_input(latex, &buffer, 2, ")", &[2]).unwrap();
    assert_eq!((step.range, step.cursor), (2..2, 3));
    assert!(bracket_input(latex, &buffer, 2, ")", &[]).is_none());

    let back = |text: &str| apply(text, |b, at| bracket_backspace(latex, b, at));
    assert_eq!(back("f(|)"), s("f|"));
    assert_eq!(back("f(|x)"), None);
    assert_eq!(wrapping(latex, "$"), Some(('$', '$')));
    assert_eq!(wrapping(Some(Language::Markdown), "$"), None);
    assert_eq!(wrapping(latex, "("), Some(('(', ')')));
}

/// 2.8's `indent.check.ts` cases for `closeEnvironment`.
#[test]
fn return_after_begin_closes_the_environment() {
    let close = |t: &str| apply(t, close_environment);
    assert_eq!(
        close("    \\begin{align*}|"),
        s("    \\begin{align*}\n        |\n    \\end{align*}")
    );
    assert_eq!(
        close("\\begin{enumerate}[label=\\roman*.]|"),
        s("\\begin{enumerate}[label=\\roman*.]\n    |\n\\end{enumerate}")
    );
    assert_eq!(close("\\begin{itemize}|\n\\end{itemize}"), None);
    assert_eq!(close("\\begin{itemize} text|"), None);
    assert_eq!(close("\\begin{it|emize}"), None);
    assert_eq!(close("% \\begin{itemize}|"), None);
    assert_eq!(
        close("\\begin{tabular}{ll} % cols|"),
        s("\\begin{tabular}{ll} % cols\n    |\n\\end{tabular}")
    );
}
