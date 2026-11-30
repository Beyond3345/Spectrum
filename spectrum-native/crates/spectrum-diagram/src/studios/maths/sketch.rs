//! Labels as they print (2.8's `sketch.tsx`): TeX sketched as text for the canvas and for the
//! label spacing's measure, with the common maths, Greek letters and units read as text.

use regex::{Captures, Regex};
use std::sync::LazyLock;

/// What each command the sketch knows prints as.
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

fn symbol(name: &str) -> &'static str {
    SYMBOLS
        .iter()
        .find(|(known, _)| *known == name)
        .map_or("", |(_, shown)| shown)
}

struct Patterns {
    frac: Regex,
    space: Regex,
    size: Regex,
    command: Regex,
}

static PATTERNS: LazyLock<Option<Patterns>> = LazyLock::new(|| {
    Some(Patterns {
        frac: Regex::new(r"\\frac\{([^{}]*)\}\{([^{}]*)\}").ok()?,
        space: Regex::new(r"\\[,;!]").ok()?,
        size: Regex::new(r"\\(tiny|scriptsize|footnotesize|small|normalsize|large|Large)\s*")
            .ok()?,
        command: Regex::new(r"\\([A-Za-z]+|%)").ok()?,
    })
});

/// TeX as the canvas sketches it, as one string: the common maths, Greek letters and units read
/// as text; dollars, font sizes, braces and every other command dropped (`\text{load}` and
/// `\mathrm{d}` leave their words). Scripts are not set: `_` and `^` are dropped with their
/// braces, so `C_1` reads `C1`.
pub(crate) fn plain(text: &str) -> String {
    let Some(p) = PATTERNS.as_ref() else {
        return text.to_owned();
    };
    // a set's \{ \} kept through the braces' removal below
    let text = text
        .replace('$', "")
        .replace("\\{", "\u{1}")
        .replace("\\}", "\u{2}");
    let text = p.frac.replace_all(&text, "($1)/($2)");
    let text = p.space.replace_all(&text, " ");
    let text = p.size.replace_all(&text, "");
    let text = p.command.replace_all(&text, |c: &Captures| symbol(&c[1]));
    text.chars()
        .filter(|c| !matches!(c, '{' | '}' | '_' | '^'))
        .map(|c| match c {
            '\u{1}' => '{',
            '\u{2}' => '}',
            c => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn tex_reads_as_it_prints() {
        assert_eq!(plain("$\\mathbf{F}_1 \\parallel \\vec{v}$"), "F1 ∥ v");
        assert_eq!(plain("$\\frac{1}{2}\\mathbf{a}$"), "(1)/(2)a");
        assert_eq!(plain("$\\cos\\theta=45^\\circ$"), "θ=45∘");
        assert_eq!(plain("\\small $\\{x\\}$ 50\\%"), "{x} 50%");
    }
}
