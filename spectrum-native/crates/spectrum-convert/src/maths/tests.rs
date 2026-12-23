//! The port against tex2typst 0.6.2 itself.
//!
//! `tests/fixtures/tex2typst.json` is every maths span found in the 2.8.1 repo's `.tex`/`.md`/`.typ` files (raw
//! and after 2.8's `typstMaths` rewrites), plus hand-written cases for each construct and the lexer's corners, each
//! run through the package's `dist/index.js` with `tex2typst(tex)`; `typst` is `null` where it threw. The last
//! 1,300 are random TeX from a token alphabet (1,000 that convert, 300 of any kind), a sample of the 120,000 the
//! port was checked against when written. Lone surrogates in the JavaScript's output are stored as U+FFFD.

use super::tex2typst;

#[test]
fn matches_tex2typst_on_every_fixture_case() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../tests/fixtures/tex2typst.json"))
            .expect("fixture parses");
    let cases = fixture.as_array().expect("fixture is a list");
    assert!(cases.len() > 2800, "fixture has {} cases", cases.len());
    let mut failures = Vec::new();
    for case in cases {
        let tex = case["tex"].as_str().expect("tex is a string");
        let want = case["typst"].as_str();
        let got = tex2typst(tex);
        if got.as_deref() != want {
            failures.push(format!("{tex:?}\n  want {want:?}\n  got  {got:?}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} differ:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}

fn t(tex: &str) -> Option<String> {
    tex2typst(tex)
}

#[test]
fn fractions_roots_and_scripts() {
    assert_eq!(t("\\frac{a}{b}").as_deref(), Some("a/b"));
    assert_eq!(t("\\frac12").as_deref(), Some("1/2"));
    assert_eq!(
        t("\\frac{\\frac{1}{x}}{1+\\frac{1}{y}}").as_deref(),
        Some("(1/x)/(1 + 1/y)")
    );
    assert_eq!(t("\\sqrt{2}").as_deref(), Some("sqrt(2)"));
    assert_eq!(t("\\sqrt[3]{x}").as_deref(), Some("root(3, x)"));
    assert_eq!(t("x_{i,j}^{n+1}").as_deref(), Some("x_(i, j)^(n + 1)"));
    assert_eq!(t("y_{a_1}'").as_deref(), Some("y'_(a_1)"));
}

#[test]
fn delimiters_fonts_and_text() {
    assert_eq!(t("\\left( \\frac{a}{b} \\right)").as_deref(), Some("(a/b)"));
    assert_eq!(
        t("\\left. \\frac{df}{dx} \\right|_{x=0}").as_deref(),
        Some("lr((d f)/(d x)|)_(x = 0)")
    );
    assert_eq!(t("\\left\\| x \\right\\|").as_deref(), Some("norm(x)"));
    assert_eq!(t("\\lfloor x \\rfloor").as_deref(), Some("floor(x)"));
    assert_eq!(t("\\mathbb{R}^n").as_deref(), Some("RR^n"));
    assert_eq!(t("\\mathrm{d}x").as_deref(), Some("dif x"));
    assert_eq!(t("\\mathbf{v}").as_deref(), Some("upright(bold(v))"));
    assert_eq!(t("\\text{if } x > 0").as_deref(), Some("\"if \" x > 0"));
    assert_eq!(
        t("\\operatorname{sgn}(x)").as_deref(),
        Some("op(\"sgn\")(x)")
    );
    assert_eq!(
        t("\\hat{x} + \\vec{v} + \\dot{x} + \\overline{AB}").as_deref(),
        Some("hat(x) + arrow(v) + dot(x) + overline(A B)")
    );
}

#[test]
fn environments() {
    assert_eq!(
        t("\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}").as_deref(),
        Some("mat(a, b; c, d)")
    );
    assert_eq!(
        t("\\begin{cases} x & x > 0 \\\\ -x & \\text{otherwise} \\end{cases}").as_deref(),
        Some("cases(x & x > 0, -x & \"otherwise\")")
    );
    assert_eq!(
        t("\\begin{aligned} a &= b + c \\\\ &= d \\end{aligned}").as_deref(),
        Some("a &= b + c \\ &= d")
    );
    assert_eq!(t("\\begin{foo} x \\end{foo}"), None);
}

#[test]
fn symbols_spaces_and_failures() {
    assert_eq!(t("\\sum_{i=1}^{n} i").as_deref(), Some("sum_(i = 1)^n i"));
    assert_eq!(
        t("\\alpha \\Omega \\to \\Rightarrow").as_deref(),
        Some("alpha Omega -> =>")
    );
    assert_eq!(t("a\\,b\\quad c").as_deref(), Some("a thin b quad c"));
    assert_eq!(
        t("\\int_0^1 f(x)\\,dx").as_deref(),
        Some("integral_0^1 f(x) thin d x")
    );
    assert_eq!(t("\\xrightarrow{f}").as_deref(), Some("xrightarrow f"));
    assert_eq!(t("\\lVert x \\rVert").as_deref(), Some("lVert x rVert"));
    // nonStrict: an unknown command keeps its name; what can't be parsed or written is None
    assert_eq!(t("\\foo").as_deref(), Some("foo"));
    assert_eq!(t("a & b"), None);
    assert_eq!(t("\\frac{a}"), None);
    assert_eq!(t("\\left( x"), None);
    assert_eq!(t("x^"), None);
}

// B-282: an argument was converted twice, so each level doubled the time (22 roots took 14 s)
#[test]
fn nested_commands_convert_once_a_level() {
    for (open, close) in [
        ("\\sqrt{", "}"),
        ("\\overline{", "}"),
        ("\\frac{1}{", "}"),
        ("\\frac{", "}{2}"),
    ] {
        let started = std::time::Instant::now();
        assert!(
            t(&format!("{}x{}", open.repeat(60), close.repeat(60))).is_some(),
            "{open}"
        );
        assert!(started.elapsed().as_secs() < 5, "{open}");
    }
    // deeper than any formula: not parsed, and no crash
    assert_eq!(
        t(&format!(
            "{}x{}",
            "\\left(".repeat(20_000),
            "\\right)".repeat(20_000)
        )),
        None
    );
    assert_eq!(t(&"\\sqrt".repeat(20_000)), None);
}
