//! Turns TeX's cryptic `Missing character: There is no … ("200B) in font cmr8!` warnings into
//! plain, actionable explanations so invisible characters, smart punctuation, pasted Unicode math
//! symbols, and CJK characters in Latin fonts are immediately obvious.

use regex::Regex;
use std::sync::LazyLock;

// Matches Tectonic/XeTeX `("200B)`, XeLaTeX/LuaLaTeX `(U+200B)`, or plain `There is no X in font F!`
static MISSING_CHAR: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::expect_used, reason = "compile-time constant regex")]
    Regex::new(
        r#"^Missing character: There is no (?P<raw>.+?)(?: \((?:"|U\+)(?P<hex>[0-9A-Fa-f]{2,6})\))? in font (?P<font>.+?)!?$"#,
    )
    .expect("valid missing-char regex")
});

/// Enriches cryptic TeX diagnostics (missing characters, unmatched braces/groups/math delimiters)
/// with a plain-English explanation and fix hint.
pub(super) fn enrich(message: &str) -> Option<String> {
    interpret(message).or_else(|| tex_error_hint(message))
}

fn tex_error_hint(message: &str) -> Option<String> {
    let trimmed = message.trim().trim_end_matches('.');
    let hint = match trimmed {
        "Missing } inserted" => "an unclosed { or mismatched $ / \\left...\\right before this line",
        "Too many }'s" => "an extra } here, or a missing { earlier",
        "Extra }, or forgotten $" => "an unmatched } or unclosed $...$ math mode earlier",
        "Extra }, or forgotten \\endgroup" => "an unmatched } or an environment that wasn't opened",
        "Extra \\endgroup" => {
            "a group or environment closed that wasn't opened (check \\begin/\\end and braces)"
        }
        "Missing $ inserted" => {
            "math syntax (like _, ^, or a math command) outside $...$, or an unescaped _ in text (use \\_)"
        }
        "Missing \\right. inserted" | "Extra \\right" => {
            "unmatched \\left / \\right delimiter pair"
        }
        "Display math should end with $$" => "check for an unclosed \\[...\\], $$...$$, or stray $",
        "Runaway argument?" => {
            "unclosed { in a command argument (missing } before a blank line or end of file)"
        }
        _ if trimmed.starts_with("File ended while scanning use of ") => {
            "unclosed { or environment before end of file"
        }
        _ if trimmed.starts_with("Paragraph ended before ")
            && trimmed.ends_with(" was complete") =>
        {
            "missing } before a blank line"
        }
        _ => return None,
    };
    Some(format!("{trimmed} — {hint}"))
}

/// Extracts the exact Unicode character from a TeX `Missing character:` warning (skipping
/// `nullfont` noise).
pub(super) fn extract_char(message: &str) -> Option<char> {
    let caps = MISSING_CHAR.captures(message.trim())?;
    let font = clean_font(caps.name("font")?.as_str());
    if font.eq_ignore_ascii_case("nullfont") {
        return None;
    }
    caps.name("hex")
        .and_then(|h| u32::from_str_radix(h.as_str(), 16).ok())
        .and_then(char::from_u32)
        .or_else(|| single_usable_char(caps.name("raw")?.as_str()))
}

/// If `message` is a TeX `Missing character:` warning, returns a clearer version naming the
/// character, its `U+XXXX` codepoint, and how to fix it. Returns `None` for other messages or
/// `nullfont` noise.
pub(super) fn interpret(message: &str) -> Option<String> {
    let caps = MISSING_CHAR.captures(message.trim())?;
    let font = clean_font(caps.name("font")?.as_str());
    if font.eq_ignore_ascii_case("nullfont") {
        return None;
    }
    let ch = extract_char(message)?;

    let code = format!("U+{:04X}", ch as u32);
    if let Some((name, hint)) = known_char(ch) {
        if is_invisible(ch) {
            return Some(format!(
                "Missing character: {name} ({code}, invisible) in font {font} — {hint}"
            ));
        }
        return Some(format!(
            "Missing character: ‘{ch}’ ({name}, {code}) in font {font} — {hint}"
        ));
    }
    if let Some((name, hint)) = math_alphanumeric(ch) {
        return Some(format!(
            "Missing character: ‘{ch}’ ({name}, {code}) in font {font} — {hint}"
        ));
    }
    if let Some((name, hint)) = super_or_subscript(ch) {
        return Some(format!(
            "Missing character: ‘{ch}’ ({name}, {code}) in font {font} — {hint}"
        ));
    }
    if is_invisible(ch) || ch.is_control() {
        return Some(format!(
            "Missing character: Invisible character ({code}) in font {font} — delete it"
        ));
    }
    if is_cjk(ch) {
        return Some(format!(
            "Missing character: ‘{ch}’ ({code}, CJK character) in font {font} — load xeCJK with a CJK font"
        ));
    }
    if is_emoji(ch) {
        return Some(format!(
            "Missing character: ‘{ch}’ ({code}, emoji) in font {font} — not supported by this font"
        ));
    }
    Some(format!("Missing character: ‘{ch}’ ({code}) in font {font}"))
}

fn clean_font(raw: &str) -> &str {
    let s = raw.trim().trim_end_matches('!');
    let s = s.split(':').next().unwrap_or(s);
    let s = s.split('/').next().unwrap_or(s);
    s.trim_matches(|c| c == '[' || c == ']' || c == '"')
}

fn single_usable_char(raw: &str) -> Option<char> {
    let mut chars = raw.chars();
    let first = chars.next()?;
    if chars.next().is_none() && first != '\u{FFFD}' {
        Some(first)
    } else {
        None
    }
}

pub(super) fn is_invisible(ch: char) -> bool {
    matches!(
        ch,
        '\u{00AD}'
            | '\u{034F}'
            | '\u{061C}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{FEFF}'
    )
}

fn is_cjk(ch: char) -> bool {
    matches!(
        ch,
        '\u{3000}'..='\u{303F}'
            | '\u{3040}'..='\u{30FF}'
            | '\u{3400}'..='\u{4DBF}'
            | '\u{4E00}'..='\u{9FFF}'
            | '\u{AC00}'..='\u{D7AF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{FF00}'..='\u{FFEF}'
    )
}

fn is_emoji(ch: char) -> bool {
    matches!(
        ch,
        '\u{1F300}'..='\u{1FAFF}' | '\u{2600}'..='\u{27BF}'
    )
}

/// Common invisible characters, spaces, smart punctuation, math symbols, and Greek letters pasted
/// from browsers, PDFs, Word, or chat.
#[allow(clippy::too_many_lines)]
fn known_char(ch: char) -> Option<(&'static str, &'static str)> {
    Some(match ch {
        // Invisible / zero-width
        '\u{200B}' => ("Zero-width space", "delete it"),
        '\u{200C}' => ("Zero-width non-joiner", "delete it"),
        '\u{200D}' => ("Zero-width joiner", "delete it"),
        '\u{FEFF}' => ("Byte-order mark / zero-width no-break space", "delete it"),
        '\u{2060}' => ("Word joiner", "delete it"),
        '\u{00AD}' => ("Soft hyphen", "delete it"),
        '\u{200E}' => ("Left-to-right mark", "delete it"),
        '\u{200F}' => ("Right-to-left mark", "delete it"),

        // Unusual spaces
        '\u{00A0}' => ("Non-breaking space", "replace with ~ or a normal space"),
        '\u{202F}' => (
            "Narrow no-break space",
            "replace with \\, or a normal space",
        ),
        '\u{2009}' => ("Thin space", "replace with \\, or a normal space"),
        '\u{2002}' => ("En space", "replace with \\enspace or a normal space"),
        '\u{2003}' => ("Em space", "replace with \\quad or a normal space"),
        '\u{200A}' => ("Hair space", "replace with \\, or a normal space"),

        // Punctuation, dashes, apostrophes & quotes
        '\u{2212}' => ("Unicode minus sign", "replace with - in math mode"),
        '\u{2010}' | '\u{2011}' => ("Unicode hyphen", "replace with -"),
        '\u{2012}' => ("Figure dash", "replace with - or --"),
        '\u{2013}' => ("En dash", "replace with --"),
        '\u{2014}' => ("Em dash", "replace with ---"),
        '\u{2018}' | '\u{201B}' => ("Left single curly quote", "replace with `"),
        '\u{2019}' => ("Right single curly quote / apostrophe", "replace with '"),
        '\u{02BC}' | '\u{02BB}' | '\u{00B4}' | '\u{2035}' => {
            ("Unicode apostrophe", "replace with '")
        }
        '\u{201C}' | '\u{201F}' => ("Left double curly quote", "replace with ``"),
        '\u{201D}' => ("Right double curly quote", "replace with ''"),
        '\u{201A}' => ("Single low quote", "replace with '"),
        '\u{201E}' => ("Double low quote", "replace with ``"),
        '\u{00AB}' => ("Left guillemet", "replace with `` or \\guillemotleft"),
        '\u{00BB}' => ("Right guillemet", "replace with '' or \\guillemotright"),
        '\u{2039}' => ("Single left angle quote", "replace with `"),
        '\u{203A}' => ("Single right angle quote", "replace with '"),
        '\u{2026}' => ("Ellipsis", "replace with \\dots"),
        '\u{2022}' => ("Bullet", "replace with \\textbullet"),

        // Common Unicode fractions
        '\u{00BD}' => ("Fraction 1/2", "use \\frac{1}{2} in math mode"),
        '\u{00BC}' => ("Fraction 1/4", "use \\frac{1}{4} in math mode"),
        '\u{00BE}' => ("Fraction 3/4", "use \\frac{3}{4} in math mode"),
        '\u{2153}' => ("Fraction 1/3", "use \\frac{1}{3} in math mode"),
        '\u{2154}' => ("Fraction 2/3", "use \\frac{2}{3} in math mode"),

        // Math operators, brackets & relations
        '\u{00D7}' => ("Multiplication sign", "use \\times in math mode"),
        '\u{00F7}' => ("Division sign", "use \\div in math mode"),
        '\u{00B1}' => ("Plus-minus sign", "use \\pm in math mode"),
        '\u{2213}' => ("Minus-plus sign", "use \\mp in math mode"),
        '\u{00B7}' => ("Middle dot", "use \\cdot in math mode"),
        '\u{00B0}' => ("Degree sign", "use ^\\circ in math mode or \\textdegree"),
        '\u{2264}' => ("Less-than or equal", "use \\le in math mode"),
        '\u{2265}' => ("Greater-than or equal", "use \\ge in math mode"),
        '\u{2260}' => ("Not equal", "use \\ne in math mode"),
        '\u{2248}' => ("Approximately equal", "use \\approx in math mode"),
        '\u{2261}' => ("Identical to", "use \\equiv in math mode"),
        '\u{2262}' => ("Not identical to", "use \\not\\equiv in math mode"),
        '\u{2245}' => ("Approximately equal / congruent", "use \\cong in math mode"),
        '\u{2243}' => ("Asymptotically equal", "use \\simeq in math mode"),
        '\u{223C}' => ("Tilde operator", "use \\sim in math mode"),
        '\u{226A}' => ("Much less-than", "use \\ll in math mode"),
        '\u{226B}' => ("Much greater-than", "use \\gg in math mode"),
        '\u{221D}' => ("Proportional to", "use \\propto in math mode"),
        '\u{2192}' => ("Right arrow", "use \\to in math mode"),
        '\u{2190}' => ("Left arrow", "use \\leftarrow in math mode"),
        '\u{2194}' => ("Left-right arrow", "use \\leftrightarrow in math mode"),
        '\u{21A6}' => ("Maps to", "use \\mapsto in math mode"),
        '\u{27F6}' => ("Long right arrow", "use \\longrightarrow in math mode"),
        '\u{21D2}' => ("Double right arrow", "use \\Rightarrow in math mode"),
        '\u{21D0}' => ("Double left arrow", "use \\Leftarrow in math mode"),
        '\u{21D4}' => (
            "Double left-right arrow",
            "use \\Leftrightarrow in math mode",
        ),
        '\u{27F9}' => (
            "Long double right arrow",
            "use \\Longrightarrow in math mode",
        ),
        '\u{27FA}' => (
            "Long double left-right arrow",
            "use \\Longleftrightarrow in math mode",
        ),
        '\u{221E}' => ("Infinity", "use \\infty in math mode"),
        '\u{2208}' => ("Element of", "use \\in in math mode"),
        '\u{2209}' => ("Not an element of", "use \\notin in math mode"),
        '\u{2282}' => ("Subset of", "use \\subset in math mode"),
        '\u{2286}' => ("Subset or equal", "use \\subseteq in math mode"),
        '\u{2283}' => ("Superset of", "use \\supset in math mode"),
        '\u{2287}' => ("Superset or equal", "use \\supseteq in math mode"),
        '\u{222A}' => ("Union", "use \\cup in math mode"),
        '\u{2229}' => ("Intersection", "use \\cap in math mode"),
        '\u{2216}' => ("Set minus", "use \\setminus in math mode"),
        '\u{2205}' => ("Empty set", "use \\emptyset in math mode"),
        '\u{2200}' => ("For all", "use \\forall in math mode"),
        '\u{2203}' => ("There exists", "use \\exists in math mode"),
        '\u{00AC}' => ("Logical NOT", "use \\neg in math mode"),
        '\u{2227}' => ("Logical AND", "use \\land in math mode"),
        '\u{2228}' => ("Logical OR", "use \\lor in math mode"),
        '\u{2202}' => ("Partial derivative", "use \\partial in math mode"),
        '\u{2207}' => ("Nabla", "use \\nabla in math mode"),
        '\u{2211}' => ("Summation", "use \\sum in math mode"),
        '\u{220F}' => ("Product", "use \\prod in math mode"),
        '\u{222B}' => ("Integral", "use \\int in math mode"),
        '\u{221A}' => ("Square root", "use \\sqrt{} in math mode"),
        '\u{2218}' => ("Ring operator", "use \\circ in math mode"),
        '\u{2217}' => ("Asterisk operator", "use \\ast in math mode"),
        '\u{2297}' => ("Tensor product", "use \\otimes in math mode"),
        '\u{2295}' => ("Direct sum", "use \\oplus in math mode"),
        '\u{22A5}' => ("Perpendicular", "use \\perp in math mode"),
        '\u{2225}' => ("Parallel", "use \\parallel in math mode"),
        '\u{2220}' => ("Angle", "use \\angle in math mode"),
        '\u{2234}' => ("Therefore", "use \\therefore in math mode"),
        '\u{2235}' => ("Because", "use \\because in math mode"),
        '\u{27E8}' => ("Left angle bracket", "use \\langle in math mode"),
        '\u{27E9}' => ("Right angle bracket", "use \\rangle in math mode"),
        '\u{2308}' => ("Left ceiling", "use \\lceil in math mode"),
        '\u{2309}' => ("Right ceiling", "use \\rceil in math mode"),
        '\u{230A}' => ("Left floor", "use \\lfloor in math mode"),
        '\u{230B}' => ("Right floor", "use \\rfloor in math mode"),
        '\u{2016}' => ("Double vertical line / norm", "use \\| in math mode"),
        '\u{2113}' => ("Script small l", "use \\ell in math mode"),
        '\u{210F}' => ("Reduced Planck constant", "use \\hbar in math mode"),
        '\u{2032}' => ("Prime", "use ' in math mode"),
        '\u{2033}' => ("Double prime", "use '' in math mode"),
        '\u{2034}' => ("Triple prime", "use ''' in math mode"),
        '\u{2020}' => ("Dagger", "use \\dagger in math mode"),
        '\u{2021}' => ("Double dagger", "use \\ddagger in math mode"),

        // Greek letters
        'α' => ("Greek alpha", "use \\alpha in math mode"),
        'β' => ("Greek beta", "use \\beta in math mode"),
        'γ' => ("Greek gamma", "use \\gamma in math mode"),
        'δ' => ("Greek delta", "use \\delta in math mode"),
        'ε' => ("Greek epsilon", "use \\varepsilon in math mode"),
        'ζ' => ("Greek zeta", "use \\zeta in math mode"),
        'η' => ("Greek eta", "use \\eta in math mode"),
        'θ' => ("Greek theta", "use \\theta in math mode"),
        'κ' => ("Greek kappa", "use \\kappa in math mode"),
        'λ' => ("Greek lambda", "use \\lambda in math mode"),
        'μ' => ("Greek mu", "use \\mu in math mode"),
        'ν' => ("Greek nu", "use \\nu in math mode"),
        'ξ' => ("Greek xi", "use \\xi in math mode"),
        'π' => ("Greek pi", "use \\pi in math mode"),
        'ρ' => ("Greek rho", "use \\rho in math mode"),
        'σ' => ("Greek sigma", "use \\sigma in math mode"),
        'τ' => ("Greek tau", "use \\tau in math mode"),
        'φ' => ("Greek phi", "use \\phi or \\varphi in math mode"),
        'χ' => ("Greek chi", "use \\chi in math mode"),
        'ψ' => ("Greek psi", "use \\psi in math mode"),
        'ω' => ("Greek omega", "use \\omega in math mode"),
        'Γ' => ("Capital Greek Gamma", "use \\Gamma in math mode"),
        'Δ' => ("Capital Greek Delta", "use \\Delta in math mode"),
        'Θ' => ("Capital Greek Theta", "use \\Theta in math mode"),
        'Λ' => ("Capital Greek Lambda", "use \\Lambda in math mode"),
        'Ξ' => ("Capital Greek Xi", "use \\Xi in math mode"),
        'Π' => ("Capital Greek Pi", "use \\Pi in math mode"),
        'Σ' => ("Capital Greek Sigma", "use \\Sigma in math mode"),
        'Φ' => ("Capital Greek Phi", "use \\Phi in math mode"),
        'Ψ' => ("Capital Greek Psi", "use \\Psi in math mode"),
        'Ω' => ("Capital Greek Omega", "use \\Omega in math mode"),

        _ => return None,
    })
}

/// Decodes Unicode Mathematical Alphanumeric Symbols (`U+1D400..=U+1D7FF`, plus the BMP
/// letterlike holes such as `ℝ`, `ℤ`, `ℕ`, `ℂ`, `ℎ`) into their plain ASCII letter and LaTeX
/// command (e.g. `𝑇` → `Mathematical italic ‘T’`, `replace with $T$ or plain T in math mode`).
fn math_alphanumeric(ch: char) -> Option<(String, String)> {
    let bmp: Option<(&str, char, &str)> = match ch {
        '\u{210E}' => Some(("Mathematical italic", 'h', "$h$ or plain h in math mode")),
        '\u{2102}' => Some(("Blackboard bold", 'C', "\\mathbb{C}")),
        '\u{210D}' => Some(("Blackboard bold", 'H', "\\mathbb{H}")),
        '\u{2115}' => Some(("Blackboard bold", 'N', "\\mathbb{N}")),
        '\u{2119}' => Some(("Blackboard bold", 'P', "\\mathbb{P}")),
        '\u{211A}' => Some(("Blackboard bold", 'Q', "\\mathbb{Q}")),
        '\u{211D}' => Some(("Blackboard bold", 'R', "\\mathbb{R}")),
        '\u{2124}' => Some(("Blackboard bold", 'Z', "\\mathbb{Z}")),
        '\u{212C}' => Some(("Mathematical script", 'B', "\\mathcal{B}")),
        '\u{2130}' => Some(("Mathematical script", 'E', "\\mathcal{E}")),
        '\u{2131}' => Some(("Mathematical script", 'F', "\\mathcal{F}")),
        '\u{210B}' => Some(("Mathematical script", 'H', "\\mathcal{H}")),
        '\u{2110}' => Some(("Mathematical script", 'I', "\\mathcal{I}")),
        '\u{2112}' => Some(("Mathematical script", 'L', "\\mathcal{L}")),
        '\u{2133}' => Some(("Mathematical script", 'M', "\\mathcal{M}")),
        '\u{211B}' => Some(("Mathematical script", 'R', "\\mathcal{R}")),
        '\u{212D}' => Some(("Mathematical Fraktur", 'C', "\\mathfrak{C}")),
        '\u{210C}' => Some(("Mathematical Fraktur", 'H', "\\mathfrak{H}")),
        '\u{2111}' => Some(("Mathematical Fraktur", 'I', "\\mathfrak{I} or \\Im")),
        '\u{211C}' => Some(("Mathematical Fraktur", 'R', "\\mathfrak{R} or \\Re")),
        '\u{2128}' => Some(("Mathematical Fraktur", 'Z', "\\mathfrak{Z}")),
        _ => None,
    };
    if let Some((style, letter, cmd)) = bmp {
        return Some((format!("{style} ‘{letter}’"), format!("replace with {cmd}")));
    }

    let cp = ch as u32;
    let latin_blocks: &[(u32, &str, &str)] = &[
        (0x1D400, "Mathematical bold", "\\mathbf"),
        (0x1D434, "Mathematical italic", ""),
        (0x1D468, "Mathematical bold italic", "\\boldsymbol"),
        (0x1D49C, "Mathematical script", "\\mathcal"),
        (0x1D4D0, "Mathematical bold script", "\\mathcal"),
        (0x1D504, "Mathematical Fraktur", "\\mathfrak"),
        (0x1D538, "Blackboard bold", "\\mathbb"),
        (0x1D56C, "Mathematical bold Fraktur", "\\mathfrak"),
        (0x1D5A0, "Mathematical sans-serif", "\\mathsf"),
        (0x1D5D4, "Mathematical sans-serif bold", "\\mathsf"),
        (0x1D608, "Mathematical sans-serif italic", "\\mathsf"),
        (0x1D63C, "Mathematical sans-serif bold italic", "\\mathsf"),
        (0x1D670, "Mathematical monospace", "\\mathtt"),
    ];
    for &(start, style, cmd) in latin_blocks {
        if (start..start + 52).contains(&cp) {
            let offset = u8::try_from(cp - start).ok()?;
            let letter = if offset < 26 {
                (b'A' + offset) as char
            } else {
                (b'a' + (offset - 26)) as char
            };
            let hint = if cmd.is_empty() {
                format!("replace with ${letter}$ or plain {letter} in math mode")
            } else {
                format!("use {cmd}{{{letter}}} in math mode")
            };
            return Some((format!("{style} ‘{letter}’"), hint));
        }
    }

    let digit_blocks: &[(u32, &str, &str)] = &[
        (0x1D7CE, "Mathematical bold digit", "\\mathbf"),
        (0x1D7D8, "Blackboard bold digit", "\\mathbb"),
        (0x1D7E2, "Mathematical sans-serif digit", "\\mathsf"),
        (0x1D7EC, "Mathematical sans-serif bold digit", "\\mathsf"),
        (0x1D7F6, "Mathematical monospace digit", "\\mathtt"),
    ];
    for &(start, style, cmd) in digit_blocks {
        if (start..start + 10).contains(&cp) {
            let digit = (b'0' + u8::try_from(cp - start).ok()?) as char;
            return Some((
                format!("{style} ‘{digit}’"),
                format!("replace with {digit} or {cmd}{{{digit}}} in math mode"),
            ));
        }
    }

    if (0x1D6A8..=0x1D7CB).contains(&cp) {
        return Some((
            "Mathematical styled Greek letter".to_owned(),
            "replace with a LaTeX Greek command (e.g. \\alpha, \\boldsymbol{\\theta}) in math mode"
                .to_owned(),
        ));
    }

    None
}

/// Decodes Unicode superscripts and subscripts (`⁰..⁹`, `₀..₉`, `ⁿ`, `ⁱ`, `⁺`, `⁻`, etc.).
fn super_or_subscript(ch: char) -> Option<(String, String)> {
    let sup = match ch {
        '\u{2070}' => Some("0"),
        '\u{00B9}' => Some("1"),
        '\u{00B2}' => Some("2"),
        '\u{00B3}' => Some("3"),
        '\u{2074}' => Some("4"),
        '\u{2075}' => Some("5"),
        '\u{2076}' => Some("6"),
        '\u{2077}' => Some("7"),
        '\u{2078}' => Some("8"),
        '\u{2079}' => Some("9"),
        '\u{207A}' => Some("+"),
        '\u{207B}' => Some("-"),
        '\u{207C}' => Some("="),
        '\u{207D}' => Some("("),
        '\u{207E}' => Some(")"),
        '\u{207F}' => Some("n"),
        '\u{2071}' => Some("i"),
        _ => None,
    };
    if let Some(s) = sup {
        return Some((
            format!("Superscript ‘{s}’"),
            format!("use ^{{{s}}} in math mode"),
        ));
    }
    let sub = match ch {
        '\u{2080}' => Some("0"),
        '\u{2081}' => Some("1"),
        '\u{2082}' => Some("2"),
        '\u{2083}' => Some("3"),
        '\u{2084}' => Some("4"),
        '\u{2085}' => Some("5"),
        '\u{2086}' => Some("6"),
        '\u{2087}' => Some("7"),
        '\u{2088}' => Some("8"),
        '\u{2089}' => Some("9"),
        '\u{208A}' => Some("+"),
        '\u{208B}' => Some("-"),
        '\u{208C}' => Some("="),
        '\u{208D}' => Some("("),
        '\u{208E}' => Some(")"),
        '\u{2090}' => Some("a"),
        '\u{2091}' => Some("e"),
        '\u{2092}' => Some("o"),
        '\u{2093}' => Some("x"),
        '\u{1D62}' => Some("i"),
        '\u{2C7C}' => Some("j"),
        '\u{2096}' => Some("k"),
        '\u{2098}' => Some("m"),
        '\u{2099}' => Some("n"),
        _ => None,
    };
    sub.map(|s| {
        (
            format!("Subscript ‘{s}’"),
            format!("use _{{{s}}} in math mode"),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::{enrich, interpret};

    #[test]
    fn enriches_cryptic_brace_and_group_errors() {
        assert_eq!(
            enrich("Missing } inserted.").unwrap(),
            "Missing } inserted — an unclosed { or mismatched $ / \\left...\\right before this line"
        );
        assert_eq!(
            enrich("Too many }'s.").unwrap(),
            "Too many }'s — an extra } here, or a missing { earlier"
        );
        assert_eq!(
            enrich("Extra \\endgroup.").unwrap(),
            "Extra \\endgroup — a group or environment closed that wasn't opened (check \\begin/\\end and braces)"
        );
        assert_eq!(
            enrich("File ended while scanning use of \\textbf.").unwrap(),
            "File ended while scanning use of \\textbf — unclosed { or environment before end of file"
        );
    }

    #[test]
    fn interprets_math_alphanumeric_scripts_and_apostrophes() {
        assert_eq!(
            interpret("Missing character: There is no \u{FFFD} (\"1D447) in font cmr8!").unwrap(),
            "Missing character: ‘𝑇’ (Mathematical italic ‘T’, U+1D447) in font cmr8 — replace with $T$ or plain T in math mode"
        );
        assert_eq!(
            interpret("Missing character: There is no ℝ (U+211D) in font cmr10!").unwrap(),
            "Missing character: ‘ℝ’ (Blackboard bold ‘R’, U+211D) in font cmr10 — replace with \\mathbb{R}"
        );
        assert_eq!(
            interpret("Missing character: There is no 𝐱 (\"1D431) in font cmr10!").unwrap(),
            "Missing character: ‘𝐱’ (Mathematical bold ‘x’, U+1D431) in font cmr10 — use \\mathbf{x} in math mode"
        );
        assert_eq!(
            interpret("Missing character: There is no ² (\"00B2) in font cmr10!").unwrap(),
            "Missing character: ‘²’ (Superscript ‘2’, U+00B2) in font cmr10 — use ^{2} in math mode"
        );
        assert_eq!(
            interpret("Missing character: There is no ₀ (\"2080) in font cmr10!").unwrap(),
            "Missing character: ‘₀’ (Subscript ‘0’, U+2080) in font cmr10 — use _{0} in math mode"
        );
        assert_eq!(
            interpret("Missing character: There is no \u{2019} (\"2019) in font cmr10!").unwrap(),
            "Missing character: ‘\u{2019}’ (Right single curly quote / apostrophe, U+2019) in font cmr10 — replace with '"
        );
    }

    #[test]
    fn interprets_tectonic_zero_width_space_with_garbled_bytes() {
        let got = interpret(
            "Missing character: There is no \u{FFFD}\u{FFFD}\u{FFFD} (\"200B) in font cmr8!",
        )
        .unwrap();
        assert_eq!(
            got,
            "Missing character: Zero-width space (U+200B, invisible) in font cmr8 — delete it"
        );
    }

    #[test]
    fn interprets_unicode_math_and_punctuation() {
        assert_eq!(
            interpret("Missing character: There is no − (U+2212) in font cmr10!").unwrap(),
            "Missing character: ‘−’ (Unicode minus sign, U+2212) in font cmr10 — replace with - in math mode"
        );
        assert_eq!(
            interpret("Missing character: There is no ≤ (\"2264) in font cmr10!").unwrap(),
            "Missing character: ‘≤’ (Less-than or equal, U+2264) in font cmr10 — use \\le in math mode"
        );
    }

    #[test]
    fn interprets_cjk_in_latin_font_and_cleans_font_name() {
        assert_eq!(
            interpret("Missing character: There is no 本 (U+672C) in font [lmroman10-regular]:mapping=tex-text;!")
                .unwrap(),
            "Missing character: ‘本’ (U+672C, CJK character) in font lmroman10-regular — load xeCJK with a CJK font"
        );
    }

    #[test]
    fn ignores_nullfont_and_unrelated_warnings() {
        assert!(interpret("Missing character: There is no x in font nullfont!").is_none());
        assert!(interpret("Overfull \\hbox (2.0pt too wide) in paragraph").is_none());
    }
}
