//! Units as siunitx 3 writes them, for the studios that write values (2.8's `units.ts`): a unit
//! typed the way people type it (kN/m, kN·m, N/mm², kΩ, µF) read into siunitx's macros, a value
//! with its unit written as `\qty{10}{\kilo\newton}` and a unit alone as `\unit{\kilo\newton\metre}`.
//! A unit it doesn't know is written literally, which siunitx 3 accepts (`\qty{3}{kip/ft}`), and
//! siunitx typed in as it is (`\qty{10}{\kilo\ohm}`) goes through untouched.
//!
//! siunitx is on for a new drawing (Settings › Diagram composer). With a drawing's "Write units
//! with siunitx" off, each method writes the text as 2.8's modes wrote it before. In a drawing
//! inserted in a document that loads physics, whose `\qty` is its own, values are written `\SI`.

use regex::{Captures, Regex};
use std::sync::LazyLock;

const PREFIXES: [(&str, &str); 10] = [
    ("G", "giga"),
    ("M", "mega"),
    ("k", "kilo"),
    ("c", "centi"),
    ("m", "milli"),
    ("u", "micro"),
    ("µ", "micro"),
    ("μ", "micro"),
    ("n", "nano"),
    ("p", "pico"),
];

const BASES: [(&str, &str); 22] = [
    ("N", "newton"),
    ("Pa", "pascal"),
    ("Ω", "ohm"),
    ("ohm", "ohm"),
    ("F", "farad"),
    ("H", "henry"),
    ("V", "volt"),
    ("A", "ampere"),
    ("Hz", "hertz"),
    ("m", "metre"),
    ("s", "second"),
    ("W", "watt"),
    ("J", "joule"),
    ("g", "gram"),
    ("°", "degree"),
    ("°C", "degreeCelsius"),
    ("K", "kelvin"),
    ("C", "coulomb"),
    ("rad", "radian"),
    ("S", "siemens"),
    ("T", "tesla"),
    // never literally: TeX reads % as a comment
    ("%", "percent"),
];

fn lookup(table: &[(&str, &'static str)], key: &str) -> Option<&'static str> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// One unit with its prefix and power (kN, mm², s^-1) as siunitx macros; `None` when it isn't one.
fn token(text: &str) -> Option<String> {
    let end = text
        .find(|c: char| c.is_ascii_digit() || matches!(c, '^' | '²' | '³' | '-'))
        .unwrap_or(text.len());
    let (name, rest) = text.split_at(end);
    if name.is_empty() {
        return None;
    }
    let sup = match rest {
        "" => "",
        "²" => "2",
        "³" => "3",
        _ => {
            let power = rest.strip_prefix('^')?;
            let power = power.strip_prefix('{').unwrap_or(power);
            let power = power.strip_suffix('}').unwrap_or(power);
            let digits = power.strip_prefix('-').unwrap_or(power);
            if digits.len() != 1 || !digits.as_bytes()[0].is_ascii_digit() {
                return None;
            }
            power
        }
    };
    let base = if let Some(base) = lookup(&BASES, name) {
        format!("\\{base}")
    } else {
        let first = name.chars().next()?;
        let (prefix, unit) = name.split_at(first.len_utf8());
        format!(
            "\\{}\\{}",
            lookup(&PREFIXES, prefix)?,
            lookup(&BASES, unit)?
        )
    };
    Some(match sup {
        "" => base,
        "2" => format!("{base}\\squared"),
        "3" => format!("{base}\\cubed"),
        other => format!("{base}\\tothe{{{other}}}"),
    })
}

/// siunitx macros as typed: `\kilo\ohm`, `\metre\per\second`, `\tothe{4}`.
fn is_macros(text: &str) -> bool {
    static MACROS: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r"^(?:\\[a-z]+(?:\{[^{}]*\})?\s*)+$").ok());
    MACROS.as_ref().is_some_and(|re| re.is_match(text))
}

const fn unit_letter(c: char) -> bool {
    c.is_ascii_alphabetic() || matches!(c, 'Ω' | '°')
}

/// A unit as siunitx's macros: kN/m → `\kilo\newton\per\metre`; kN m, kN·m and kN\,m →
/// `\kilo\newton\metre`; `\kilo\ohm` as typed. `None` when any part of it is unknown.
pub fn si_unit(typed: &str) -> Option<String> {
    let text = typed.replace('$', "").replace('\u{2126}', "Ω");
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if is_macros(text) {
        return Some(text.split_whitespace().collect());
    }
    // the parts between products, and each / as a part of its own
    let mut parts: Vec<String> = Vec::new();
    let mut part = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        let next = chars.get(at + 1).copied();
        let skip = if c == '\\' && matches!(next, Some(',' | ';')) {
            2
        } else if chars[at..].starts_with(&['\\', 'c', 'd', 'o', 't']) {
            5
        } else {
            // a product sign, or a full stop between two units
            let between = c == '.'
                && at > 0
                && unit_letter(chars[at - 1])
                && next.is_some_and(|n| unit_letter(n) || matches!(n, 'µ' | 'μ'));
            usize::from(between || c == '/' || c.is_whitespace() || matches!(c, '·' | '⋅' | '*'))
        };
        if skip == 0 {
            part.push(c);
            at += 1;
            continue;
        }
        if !part.is_empty() {
            parts.push(std::mem::take(&mut part));
        }
        if c == '/' {
            parts.push("/".into());
        }
        at += skip;
    }
    if !part.is_empty() {
        parts.push(part);
    }
    let mut out = String::new();
    let mut per = false;
    for part in &parts {
        if part == "/" {
            if per || out.is_empty() {
                return None;
            }
            per = true;
            out.push_str("\\per");
        } else {
            out.push_str(&token(part)?);
        }
    }
    // a / with nothing after it
    (!out.is_empty() && !out.ends_with("\\per")).then_some(out)
}

/// A unit siunitx can take literally: plain letters, digits and / . ^, the TeX spacing written as
/// siunitx's product.
fn literal(typed: &str) -> Option<String> {
    static SPACING: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\\[,;]|\s+").ok());
    static LITERAL: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r"^[A-Za-z][A-Za-z0-9/.^{}-]*$").ok());
    let text = typed.replace('$', "");
    let text = SPACING.as_ref()?.replace_all(&text, ".");
    let text = text.trim();
    LITERAL.as_ref()?.is_match(text).then(|| text.to_owned())
}

/// A number as typed, with a typographic minus allowed: the whole match and the number.
fn number(text: &str) -> Option<(usize, &str)> {
    static NUMBER: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(r"^\s*([-+−]?(?:\d+(?:[.,]\d*)?|[.,]\d+)(?:[eE][-+−]?\d+)?)\s*").ok()
    });
    let found = NUMBER.as_ref()?.captures(text)?;
    Some((found.get(0)?.end(), found.get(1)?.as_str()))
}

/// What a studio writes its values and units with. `used` turns true once siunitx is written, for
/// the studio to add it to its packages. Off, every method writes what 2.8's modes wrote before
/// siunitx, so a drawing without the switch exports exactly as it did.
#[derive(Clone, Debug)]
pub struct UnitWriter {
    pub on: bool,
    pub used: bool,
    physics: bool,
}

impl UnitWriter {
    /// `on`: the drawing's `style.siUnits`; `physics`: its `style.physics`.
    pub fn new(on: bool, physics: bool) -> Self {
        Self {
            on,
            used: false,
            physics,
        }
    }

    const fn qty_macro(&self) -> &'static str {
        if self.physics { "\\SI" } else { "\\qty" }
    }

    fn written(unit: &str) -> String {
        si_unit(unit)
            .or_else(|| literal(unit))
            .unwrap_or_else(|| unit.to_owned())
    }

    /// `\qty{10}{\kilo\newton}`; off, `$10$\,kN`.
    pub fn qty(&mut self, value: &str, unit: &str) -> String {
        if !self.on {
            return format!("${value}$\\,{unit}");
        }
        self.used = true;
        format!("{}{{{value}}}{{{}}}", self.qty_macro(), Self::written(unit))
    }

    /// Maths, then a value: `$R_{Ay} = \qty{10}{\kilo\newton}$`; off, `$R_{Ay} = 10$\,kN`.
    pub fn equals(&mut self, maths: &str, value: &str, unit: &str) -> String {
        if !self.on {
            return format!("${maths} = {value}$\\,{unit}");
        }
        format!("${maths} = {}$", self.qty(value, unit))
    }

    /// A unit alone, as in an axis title: `\unit{\kilo\newton\metre}`; off, as given.
    pub fn unit(&mut self, unit: &str) -> String {
        if !self.on {
            return unit.to_owned();
        }
        self.used = true;
        format!("\\unit{{{}}}", Self::written(unit))
    }

    /// A number alone: `\num{-24.1}`; off, `$-24.1$`.
    pub fn num(&mut self, value: &str) -> String {
        if !self.on {
            return format!("${value}$");
        }
        self.used = true;
        format!("\\num{{{value}}}")
    }

    /// Text a user typed that reads as a number and a unit (10 kΩ, 4.7 µF, 4.7<\kilo\ohm>), as
    /// `\qty`; `None` when it doesn't, or when off, so the studio writes it as typed.
    pub fn typed(&mut self, text: &str) -> Option<String> {
        static THOUSANDS: LazyLock<Option<Regex>> =
            LazyLock::new(|| Regex::new(r"^([-+]?\d{1,3}),(\d{3})$").ok());
        if !self.on {
            return None;
        }
        let (end, value) = number(text)?;
        let rest = text[end..].trim();
        let unit = rest
            .strip_prefix('<')
            .and_then(|r| r.strip_suffix('>'))
            .filter(|inner| !inner.is_empty() && !inner.contains(['<', '>']))
            .map_or(rest, str::trim);
        if unit.is_empty() {
            return None;
        }
        let macros = si_unit(unit).or_else(|| literal(unit))?;
        self.used = true;
        // 2,200: a thousands comma, which siunitx would read as a decimal one
        let value = value.replace('−', "-");
        let value = THOUSANDS.as_ref()?.replace(&value, "$1$2");
        Some(format!("{}{{{value}}}{{{macros}}}", self.qty_macro()))
    }

    /// An axis title ending in a unit in brackets, `Load (kN)` or `σ [MPa]`, with the unit as
    /// `\unit` when it's a known one.
    pub fn title(&mut self, text: &str) -> String {
        if !self.on {
            return text.to_owned();
        }
        let trimmed = text.trim_end();
        let Some(close) = trimmed
            .chars()
            .next_back()
            .filter(|c| matches!(c, ')' | ']'))
        else {
            return text.to_owned();
        };
        let inside = &trimmed[..trimmed.len() - 1];
        let Some(open_at) = inside.rfind(['(', '[', ')', ']']) else {
            return text.to_owned();
        };
        let open = &inside[open_at..=open_at];
        // after a space (or nothing), so G(s) stays maths
        let before = &inside[..open_at];
        if matches!(open, ")" | "]")
            || before
                .chars()
                .next_back()
                .is_some_and(|c| !c.is_whitespace())
        {
            return text.to_owned();
        }
        let Some(macros) = si_unit(&inside[open_at + 1..]) else {
            return text.to_owned();
        };
        self.used = true;
        format!("{before}{open}\\unit{{{macros}}}{close}")
    }
}

/// Each macro's name as printed: kilo → k, newton → N.
fn shown(name: &str) -> Option<&'static str> {
    PREFIXES
        .iter()
        .filter(|(k, _)| !matches!(*k, "u" | "μ"))
        .chain(BASES.iter().filter(|(k, _)| *k != "ohm"))
        .find(|(_, v)| *v == name)
        .map(|(k, _)| *k)
}

/// A unit's macros as siunitx prints them: kN m, after `\per` a negative power (kN m⁻¹); `None`
/// when one is unknown.
fn unit_text(macros: &str) -> Option<String> {
    let mut names = Vec::new();
    for piece in macros.split('\\').skip(1) {
        if piece.is_empty() || !piece.chars().all(|c| c.is_ascii_alphabetic()) {
            return None;
        }
        names.push(piece);
    }
    if !macros.starts_with('\\') && !macros.trim().is_empty() {
        return None;
    }
    let is_prefix = |n: &str| PREFIXES.iter().any(|(_, v)| *v == n);
    let is_base = |n: &str| BASES.iter().any(|(_, v)| *v == n);
    let mut out = Vec::new();
    let mut at = 0;
    while at < names.len() {
        let per = names[at] == "per";
        at += usize::from(per);
        let prefix = names.get(at).copied().filter(|n| is_prefix(n));
        at += usize::from(prefix.is_some());
        let base = names.get(at).copied().filter(|n| is_base(n))?;
        at += 1;
        let power = match names.get(at).copied() {
            Some("squared") => 2,
            Some("cubed") => 3,
            _ => 1,
        };
        at += usize::from(power > 1);
        let raised = match (per, power) {
            (true, 1) => "⁻¹",
            (true, 2) => "⁻²",
            (true, _) => "⁻³",
            (false, 2) => "²",
            (false, 3) => "³",
            (false, _) => "",
        };
        out.push(format!(
            "{}{}{raised}",
            prefix.and_then(shown).unwrap_or(""),
            shown(base)?
        ));
    }
    Some(out.join(" "))
}

/// siunitx's macros as the text they print, so a canvas shows a label as it will read and guesses
/// its width from that.
pub fn units_as_text(tex: &str) -> String {
    static QTY: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r"\\(?:qty|SI)\{([^{}]*)\}\{([^{}]*)\}").ok());
    static UNIT: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r"\\(?:unit|si)\{([^{}]*)\}").ok());
    static NUM: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\\num\{([^{}]*)\}").ok());
    static NAME: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\\([a-zA-Z]+)").ok());
    let (Some(qty), Some(unit), Some(num), Some(name)) =
        (QTY.as_ref(), UNIT.as_ref(), NUM.as_ref(), NAME.as_ref())
    else {
        return tex.to_owned();
    };
    let text = qty.replace_all(tex, |c: &Captures| {
        format!(
            "{} {}",
            &c[1],
            unit_text(&c[2]).unwrap_or_else(|| c[2].to_owned())
        )
    });
    let text = unit.replace_all(&text, |c: &Captures| {
        unit_text(&c[1]).unwrap_or_else(|| c[1].to_owned())
    });
    let text = num.replace_all(&text, "$1");
    name.replace_all(&text, |c: &Captures| match &c[1] {
        "per" => "/".to_owned(),
        "squared" => "²".to_owned(),
        "cubed" => "³".to_owned(),
        other => shown(other).map_or_else(|| c[0].to_owned(), str::to_owned),
    })
    .into_owned()
}

/// siunitx's commands as typed in a label: `\qty{1}{\kilo\ohm}`, `\SI`, `\num`, `\unit` (not
/// `\sin`, `\angle` or `\unitlength`).
fn uses_siunitx(text: &str) -> bool {
    static SIUNITX: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(r"\\(?:qty|SI|si|num|unit|ang|qtyrange|numrange|qtylist|numlist|qtyproduct|numproduct|SIrange|SIlist|complexqty|complexnum)\b").ok()
    });
    SIUNITX.as_ref().is_some_and(|re| re.is_match(text))
}

/// The packages the labels' own maths needs, in every studio's figure (2.8.1's fix): amssymb for
/// `\mathbb` and `\mathfrak`, siunitx for its commands typed in a label.
pub fn maths_packages<S: AsRef<str>>(texts: &[S]) -> Vec<String> {
    static AMSSYMB: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r"\\math(?:bb|frak)\b").ok());
    let mut packages = Vec::new();
    if texts
        .iter()
        .any(|t| AMSSYMB.as_ref().is_some_and(|re| re.is_match(t.as_ref())))
    {
        packages.push("amssymb".to_owned());
    }
    if texts.iter().any(|t| uses_siunitx(t.as_ref())) {
        packages.push("siunitx".to_owned());
    }
    packages
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_typed_the_way_people_type_them() {
        for (typed, macros) in [
            ("kN/m", "\\kilo\\newton\\per\\metre"),
            ("kN m", "\\kilo\\newton\\metre"),
            ("kN·m", "\\kilo\\newton\\metre"),
            ("kN\\,m", "\\kilo\\newton\\metre"),
            ("kN.m", "\\kilo\\newton\\metre"),
            ("N/mm²", "\\newton\\per\\milli\\metre\\squared"),
            ("N/mm^2", "\\newton\\per\\milli\\metre\\squared"),
            ("s^-1", "\\second\\tothe{-1}"),
            ("s^{-1}", "\\second\\tothe{-1}"),
            ("kΩ", "\\kilo\\ohm"),
            ("k\u{2126}", "\\kilo\\ohm"),
            ("µF", "\\micro\\farad"),
            ("uF", "\\micro\\farad"),
            ("°C", "\\degreeCelsius"),
            ("%", "\\percent"),
            ("\\kilo \\ohm", "\\kilo\\ohm"),
            ("$\\metre\\per\\second$", "\\metre\\per\\second"),
        ] {
            assert_eq!(si_unit(typed).as_deref(), Some(macros), "{typed}");
        }
        for unknown in ["", "kip/ft", "N//m", "/m", "N/", "furlong"] {
            assert_eq!(si_unit(unknown), None, "{unknown}");
        }
    }

    #[test]
    fn values_are_siunitx_by_default_and_plain_when_off() {
        let mut on = UnitWriter::new(true, false);
        assert_eq!(on.qty("10", "kN"), "\\qty{10}{\\kilo\\newton}");
        assert!(on.used);
        assert_eq!(on.qty("3", "kip/ft"), "\\qty{3}{kip/ft}");
        assert_eq!(
            on.equals("R_{Ay}", "10", "kN"),
            "$R_{Ay} = \\qty{10}{\\kilo\\newton}$"
        );
        assert_eq!(on.unit("kN m"), "\\unit{\\kilo\\newton\\metre}");
        assert_eq!(on.num("-24.1"), "\\num{-24.1}");
        let mut off = UnitWriter::new(false, false);
        assert_eq!(off.qty("10", "kN"), "$10$\\,kN");
        assert_eq!(off.equals("R_{Ay}", "10", "kN"), "$R_{Ay} = 10$\\,kN");
        assert_eq!(off.unit("kN m"), "kN m");
        assert_eq!(off.num("-24.1"), "$-24.1$");
        assert_eq!(off.typed("10 kΩ"), None);
        assert!(!off.used);
        assert_eq!(
            UnitWriter::new(true, true).qty("10", "kN"),
            "\\SI{10}{\\kilo\\newton}"
        );
    }

    #[test]
    fn typed_values_become_qty() {
        let mut w = UnitWriter::new(true, false);
        for (typed, written) in [
            ("10 kΩ", "\\qty{10}{\\kilo\\ohm}"),
            ("4.7µF", "\\qty{4.7}{\\micro\\farad}"),
            ("4.7<\\kilo\\ohm>", "\\qty{4.7}{\\kilo\\ohm}"),
            ("−5 V", "\\qty{-5}{\\volt}"),
            ("2,200 ohm", "\\qty{2200}{\\ohm}"),
            ("1e3 Hz", "\\qty{1e3}{\\hertz}"),
            ("3 kip/ft", "\\qty{3}{kip/ft}"),
        ] {
            assert_eq!(w.typed(typed).as_deref(), Some(written), "{typed}");
        }
        // a value already written with siunitx, a name, or a number alone stays as typed
        for kept in ["\\qty{10}{\\kilo\\ohm}", "R_1", "10", "10 Ω?"] {
            assert_eq!(w.typed(kept), None, "{kept}");
        }
    }

    #[test]
    fn titles_take_a_unit_in_brackets() {
        let mut w = UnitWriter::new(true, false);
        assert_eq!(w.title("Load (kN)"), "Load (\\unit{\\kilo\\newton})");
        assert_eq!(w.title("σ [ MPa ]  "), "σ [\\unit{\\mega\\pascal}]");
        assert_eq!(w.title("G(s)"), "G(s)");
        assert_eq!(w.title("Count (items)"), "Count (items)");
        assert_eq!(
            UnitWriter::new(false, false).title("Load (kN)"),
            "Load (kN)"
        );
    }

    #[test]
    fn macros_read_as_the_text_they_print() {
        assert_eq!(units_as_text("\\qty{10}{\\kilo\\ohm}"), "10 kΩ");
        assert_eq!(
            units_as_text("$w = \\SI{5}{\\kilo\\newton\\per\\metre}$"),
            "$w = 5 kN m⁻¹$"
        );
        assert_eq!(
            units_as_text("\\unit{\\newton\\per\\milli\\metre\\squared}"),
            "N mm⁻²"
        );
        assert_eq!(units_as_text("\\num{3e8} \\micro\\farad"), "3e8 µF");
        assert_eq!(
            units_as_text("\\qty{3}{kip/ft} \\alpha"),
            "3 kip/ft \\alpha"
        );
    }

    /// 2.8's `labelPackages.check.ts`.
    #[test]
    fn a_labels_own_siunitx_loads_its_package() {
        assert_eq!(maths_packages(&["\\qty{1}{\\kilo\\ohm}"]), ["siunitx"]);
        assert_eq!(
            maths_packages(&[
                "$\\SI{4.7}{\\micro\\farad}$",
                "\\num{3e8}",
                "\\unit{\\metre\\per\\second}",
                "\\ang{30}"
            ]),
            ["siunitx"]
        );
        assert_eq!(
            maths_packages(&["$\\sin\\theta$", "$\\angle A$", "\\unitlength", "plain"]),
            [] as [&str; 0]
        );
        assert_eq!(
            maths_packages(&["$\\mathbb{R}$", "\\qtyrange{1}{2}{\\volt}"]),
            ["amssymb", "siunitx"]
        );
    }
}
