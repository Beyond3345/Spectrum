//! Labels as they print (2.8's `sketch.tsx`): TeX sketched as text on a canvas, with real
//! subscripts and superscripts and no markup, so `A_y` and `q_0` read as they will in the PDF.
//! The compiled preview still sets them exactly.

use super::{GRID_PX, P, f};
use crate::scene::{Paint, Shape};
use crate::units::units_as_text;
use regex::{Captures, Regex};
use std::sync::LazyLock;

/// The maths a label commonly has, as the characters it prints.
const SYMBOLS: &[(&str, &str)] = &[
    ("Omega", "Ω"),
    ("mu", "µ"),
    ("pi", "π"),
    ("int", "∫"),
    ("approx", "≈"),
    ("cdot", "·"),
    ("times", "×"),
    ("%", "%"),
    ("alpha", "α"),
    ("beta", "β"),
    ("gamma", "γ"),
    ("delta", "δ"),
    ("epsilon", "ε"),
    ("varepsilon", "ε"),
    ("zeta", "ζ"),
    ("eta", "η"),
    ("theta", "θ"),
    ("kappa", "κ"),
    ("lambda", "λ"),
    ("nu", "ν"),
    ("xi", "ξ"),
    ("rho", "ρ"),
    ("sigma", "σ"),
    ("tau", "τ"),
    ("phi", "φ"),
    ("varphi", "φ"),
    ("chi", "χ"),
    ("psi", "ψ"),
    ("omega", "ω"),
    ("Gamma", "Γ"),
    ("Delta", "Δ"),
    ("Theta", "Θ"),
    ("Lambda", "Λ"),
    ("Sigma", "Σ"),
    ("Phi", "Φ"),
    ("Psi", "Ψ"),
    ("iota", "ι"),
    ("upsilon", "υ"),
    ("Xi", "Ξ"),
    ("Pi", "Π"),
    ("Upsilon", "Υ"),
    ("parallel", "∥"),
    ("perp", "⊥"),
    ("pm", "±"),
    ("mp", "∓"),
    ("le", "≤"),
    ("leq", "≤"),
    ("ge", "≥"),
    ("geq", "≥"),
    ("ne", "≠"),
    ("neq", "≠"),
    ("ll", "≪"),
    ("gg", "≫"),
    ("infty", "∞"),
    ("degree", "°"),
    ("circ", "∘"),
    ("angle", "∠"),
    ("sum", "∑"),
    ("prod", "∏"),
    ("ell", "ℓ"),
    ("hbar", "ℏ"),
    ("aleph", "ℵ"),
    ("partial", "∂"),
    ("nabla", "∇"),
    ("prime", "′"),
    ("div", "÷"),
    ("ast", "∗"),
    ("star", "⋆"),
    ("bullet", "•"),
    ("ldots", "…"),
    ("dots", "…"),
    ("cdots", "⋯"),
    ("equiv", "≡"),
    ("cong", "≅"),
    ("sim", "∼"),
    ("simeq", "≃"),
    ("propto", "∝"),
    ("mid", "∣"),
    ("vert", "|"),
    ("lvert", "|"),
    ("rvert", "|"),
    ("Vert", "‖"),
    ("colon", ":"),
    ("langle", "⟨"),
    ("rangle", "⟩"),
    ("lfloor", "⌊"),
    ("rfloor", "⌋"),
    ("lceil", "⌈"),
    ("rceil", "⌉"),
    ("otimes", "⊗"),
    ("oplus", "⊕"),
    // sets and logic
    ("in", "∈"),
    ("notin", "∉"),
    ("ni", "∋"),
    ("subset", "⊂"),
    ("subseteq", "⊆"),
    ("supset", "⊃"),
    ("supseteq", "⊇"),
    ("cup", "∪"),
    ("cap", "∩"),
    ("setminus", "∖"),
    ("emptyset", "∅"),
    ("varnothing", "∅"),
    ("forall", "∀"),
    ("exists", "∃"),
    ("nexists", "∄"),
    ("neg", "¬"),
    ("lnot", "¬"),
    ("land", "∧"),
    ("wedge", "∧"),
    ("lor", "∨"),
    ("vee", "∨"),
    ("top", "⊤"),
    ("bot", "⊥"),
    // arrows, as a commutative diagram labels its maps
    ("to", "→"),
    ("rightarrow", "→"),
    ("longrightarrow", "⟶"),
    ("leftarrow", "←"),
    ("gets", "←"),
    ("longleftarrow", "⟵"),
    ("leftrightarrow", "↔"),
    ("mapsto", "↦"),
    ("longmapsto", "⟼"),
    ("Rightarrow", "⇒"),
    ("implies", "⇒"),
    ("Leftarrow", "⇐"),
    ("Leftrightarrow", "⇔"),
    ("iff", "⇔"),
    ("uparrow", "↑"),
    ("downarrow", "↓"),
    ("hookrightarrow", "↪"),
    ("hookleftarrow", "↩"),
    ("twoheadrightarrow", "↠"),
    ("rightharpoonup", "⇀"),
    ("leftharpoonup", "↼"),
    ("rightleftharpoons", "⇌"),
];

/// The command that prints a sign pdfLaTeX has no character for (Ω, θ, ≤, →); `None` for any other
/// character, and for those LaTeX alone has no command for.
pub(crate) fn sign_name(sign: char) -> Option<&'static str> {
    // these look as typed: \epsilon and \phi print another shape
    let own = match sign {
        '\u{2126}' => Some("Omega"),
        'μ' => Some("mu"),
        'ε' => Some("varepsilon"),
        'φ' => Some("varphi"),
        _ => None,
    };
    let known = matches!(sign, '\u{370}'..='\u{3ff}' | '\u{2100}'..='\u{2bff}');
    own.or_else(|| {
        let mut buffer = [0; 4];
        let shown: &str = sign.encode_utf8(&mut buffer);
        let named = SYMBOLS.iter().find(|(_, s)| known && *s == shown);
        named.map(|(name, _)| *name)
    })
    // amssymb's
    .filter(|name| !matches!(*name, "nexists" | "twoheadrightarrow"))
}

/// [`sign_name`] the other way.
pub(crate) fn sign_of(name: &str) -> Option<char> {
    if name == "mu" {
        return Some('μ');
    }
    let sign = SYMBOLS.iter().find(|(n, _)| *n == name)?.1.chars().next()?;
    (sign_name(sign) == Some(name)).then_some(sign)
}

fn regex(pattern: &str) -> Option<Regex> {
    Regex::new(pattern).ok()
}

/// [`plain`], but a `_` or `^` is left for [`script_runs`] to read.
fn run_text(text: &str) -> String {
    static FRAC: LazyLock<Option<Regex>> =
        LazyLock::new(|| regex(r"\\frac\{([^{}]*)\}\{([^{}]*)\}"));
    static SPACE: LazyLock<Option<Regex>> = LazyLock::new(|| regex(r"\\[,;!]"));
    static SIZE: LazyLock<Option<Regex>> = LazyLock::new(|| {
        regex(r"\\(tiny|scriptsize|footnotesize|small|normalsize|large|Large)\s*")
    });
    static NAME: LazyLock<Option<Regex>> = LazyLock::new(|| regex(r"\\([A-Za-z]+|%)"));
    let (Some(frac), Some(space), Some(size), Some(name)) =
        (FRAC.as_ref(), SPACE.as_ref(), SIZE.as_ref(), NAME.as_ref())
    else {
        return text.to_owned();
    };
    // a set's \{ \} kept through the braces' removal below
    let text = text
        .replace('$', "")
        .replace("\\{", "\u{1}")
        .replace("\\}", "\u{2}");
    let text = frac.replace_all(&text, "($1)/($2)");
    let text = space.replace_all(&text, " ");
    let text = size.replace_all(&text, "");
    let text = name.replace_all(&text, |c: &Captures| {
        SYMBOLS
            .iter()
            .find(|(name, _)| *name == &c[1])
            .map_or("", |(_, shown)| shown)
    });
    text.replace(['{', '}'], "")
        .replace('\u{1}', "{")
        .replace('\u{2}', "}")
}

/// TeX as the canvas sketches it, as one string: the common maths, Greek letters and units read
/// as text; dollars, font sizes, braces and every other command dropped. `_` and `^` are dropped
/// with their braces, so `C_1` reads C1.
pub fn plain(text: &str) -> String {
    run_text(text).replace(['_', '^'], "")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shift {
    Sub,
    Super,
}

/// A stretch of a label: on the line, or a subscript or superscript.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub shift: Option<Shift>,
}

/// TeX as runs of text, a subscript or superscript its own run as the preview sets it: `C_1`,
/// `R_{in}`, `V^2`, `v_\mu`. siunitx's macros read as what they print.
pub fn script_runs(tex: &str) -> Vec<Run> {
    static SCRIPT: LazyLock<Option<Regex>> =
        LazyLock::new(|| regex(r"([_^])(?:\{((?:[^{}]|\{[^{}]*\})*)\}|(\\[A-Za-z]+|[^\s{}]))"));
    let tex = units_as_text(tex);
    let mut runs: Vec<Run> = Vec::new();
    let mut push = |text: &str, shift: Option<Shift>| {
        let text = run_text(text);
        if !text.is_empty() {
            runs.push(Run { text, shift });
        }
    };
    let mut last = 0;
    for found in SCRIPT
        .as_ref()
        .into_iter()
        .flat_map(|re| re.captures_iter(&tex))
    {
        let Some(whole) = found.get(0) else { continue };
        push(&tex[last..whole.start()], None);
        let script = found
            .get(2)
            .or_else(|| found.get(3))
            .map_or("", |m| m.as_str());
        let shift = if &found[1] == "_" {
            Shift::Sub
        } else {
            Shift::Super
        };
        push(script, Some(shift));
        last = whole.end();
    }
    push(&tex[last..], None);
    runs
}

/// How much smaller a subscript or superscript is set.
const SCRIPT_SCALE: f64 = 0.7;

#[allow(clippy::cast_precision_loss, reason = "a label's characters")]
fn run_width(run: &Run, font: f64) -> f64 {
    let scale = if run.shift.is_some() {
        SCRIPT_SCALE
    } else {
        1.
    };
    run.text.chars().count() as f64 * scale * 0.6 * font
}

/// A sketched label's size `(w, h)` for text `font` high, in whatever the canvas measures in: a
/// script run is set at 70 %, and a label with one is taller.
// ponytail: an average character's width, not the font's metrics; close enough to keep labels
// off symbols
pub fn label_size(runs: &[Run], font: f64) -> (f64, f64) {
    let width: f64 = runs.iter().map(|run| run_width(run, font)).sum();
    let tall = runs.iter().any(|run| run.shift.is_some());
    (width, font * if tall { 1.4 } else { 1.1 })
}

/// A label on the canvas, centred on `at` (grid steps, y up), `px` high at 100 %: its runs side by
/// side, a subscript lowered and a superscript raised.
pub fn label_shapes(at: P, tex: &str, px: f32, paint: Paint) -> Vec<Shape> {
    let runs = script_runs(tex);
    // grid steps a pixel at 100 %
    let font = f64::from(px / GRID_PX);
    let (width, _) = label_size(&runs, font);
    let mut x = at.x - width / 2.;
    runs.iter()
        .map(|run| {
            let w = run_width(run, font);
            let (size, lift) = match run.shift {
                None => (px, 0.),
                Some(Shift::Sub) => (px * f(SCRIPT_SCALE), -0.3 * font),
                Some(Shift::Super) => (px * f(SCRIPT_SCALE), 0.35 * font),
            };
            let centre = P::new(x + w / 2., at.y + lift);
            x += w;
            Shape::Text {
                at: centre.on_canvas(),
                text: run.text.clone(),
                size,
                paint,
                backed: false,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str, shift: Option<Shift>) -> Run {
        Run {
            text: text.into(),
            shift,
        }
    }

    #[test]
    fn labels_read_as_they_print() {
        assert_eq!(plain("$R_{in}$"), "Rin");
        assert_eq!(plain("\\small 4.7\\,k\\Omega"), "4.7 kΩ");
        assert_eq!(plain("\\frac{1}{sC}"), "(1)/(sC)");
        assert_eq!(plain("\\{a\\} \\mathrm{d}x"), "{a} dx");
        assert_eq!(
            script_runs("V_{DD}^2"),
            [
                run("V", None),
                run("DD", Some(Shift::Sub)),
                run("2", Some(Shift::Super))
            ]
        );
        assert_eq!(
            script_runs("v_\\mu x"),
            [run("v", None), run("µ", Some(Shift::Sub)), run(" x", None)]
        );
        assert_eq!(script_runs("\\qty{10}{\\kilo\\ohm}"), [run("10 kΩ", None)]);
    }

    #[test]
    fn a_label_with_a_script_is_taller_and_its_runs_sit_side_by_side() {
        let runs = script_runs("R_1");
        let (w, h) = label_size(&runs, 1.);
        assert!((w - 1.02).abs() < 1e-9 && (h - 1.4).abs() < 1e-9, "{w} {h}");
        assert_eq!(label_size(&script_runs("R"), 2.), (1.2, 2.2));
        let shapes = label_shapes(P::new(0., 0.), "R_1", 10., Paint::Ink);
        let [
            Shape::Text {
                at: r, size: big, ..
            },
            Shape::Text {
                at: one,
                size: small,
                ..
            },
        ] = &shapes[..]
        else {
            panic!("{shapes:?}")
        };
        assert!(r.x < one.x && one.y > r.y && small < big);
    }
}
