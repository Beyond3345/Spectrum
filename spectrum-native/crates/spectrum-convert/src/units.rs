//! siunitx's quantities and the typed units of `TYPST_STYLE.md`: 2.8's `services/convert/units.js`.
//! `\qty{4.7}{\kilo\ohm}` is 4.7~kΩ, `\num{7790}` is 7,790 and `\ang{22.5}` is 22.5°. Each unit is
//! its macro and its symbol, so a quantity reads the same in both languages.

use std::fmt::Write as _;
use std::sync::LazyLock;

use regex::Regex;

use crate::js::{json_string, regex};

pub(crate) const PREFIXES: &[(&str, &str)] = &[
    ("quecto", "q"),
    ("ronto", "r"),
    ("yocto", "y"),
    ("zepto", "z"),
    ("atto", "a"),
    ("femto", "f"),
    ("pico", "p"),
    ("nano", "n"),
    ("micro", "µ"),
    ("milli", "m"),
    ("centi", "c"),
    ("deci", "d"),
    ("deca", "da"),
    ("deka", "da"),
    ("hecto", "h"),
    ("kilo", "k"),
    ("mega", "M"),
    ("giga", "G"),
    ("tera", "T"),
    ("peta", "P"),
    ("exa", "E"),
    ("zetta", "Z"),
    ("yotta", "Y"),
    ("ronna", "R"),
    ("quetta", "Q"),
    ("kibi", "Ki"),
    ("mebi", "Mi"),
    ("gibi", "Gi"),
    ("tebi", "Ti"),
];

pub(crate) const UNITS: &[(&str, &str)] = &[
    ("ampere", "A"),
    ("candela", "cd"),
    ("kelvin", "K"),
    ("kilogram", "kg"),
    ("gram", "g"),
    ("metre", "m"),
    ("meter", "m"),
    ("mole", "mol"),
    ("second", "s"),
    ("becquerel", "Bq"),
    ("degreeCelsius", "°C"),
    ("coulomb", "C"),
    ("farad", "F"),
    ("gray", "Gy"),
    ("hertz", "Hz"),
    ("henry", "H"),
    ("joule", "J"),
    ("katal", "kat"),
    ("lumen", "lm"),
    ("lux", "lx"),
    ("newton", "N"),
    ("ohm", "Ω"),
    ("pascal", "Pa"),
    ("radian", "rad"),
    ("siemens", "S"),
    ("sievert", "Sv"),
    ("steradian", "sr"),
    ("tesla", "T"),
    ("volt", "V"),
    ("watt", "W"),
    ("weber", "Wb"),
    ("astronomicalunit", "au"),
    ("bel", "B"),
    ("dalton", "Da"),
    ("day", "d"),
    ("decibel", "dB"),
    ("degree", "°"),
    ("electronvolt", "eV"),
    ("hectare", "ha"),
    ("hour", "h"),
    ("litre", "L"),
    ("liter", "L"),
    ("arcminute", "′"),
    ("minute", "min"),
    ("arcsecond", "″"),
    ("neper", "Np"),
    ("tonne", "t"),
    ("percent", "%"),
    ("angstrom", "Å"),
    ("bar", "bar"),
    ("barn", "b"),
    ("knot", "kn"),
    ("mmHg", "mmHg"),
    ("atomicmassunit", "u"),
    ("bit", "bit"),
    ("byte", "B"),
];

fn lookup(table: &[(&str, &'static str)], name: &str) -> Option<&'static str> {
    table.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
}

/// A unit written straight after its number, as siunitx sets them: 22.5°, not 22.5 °.
fn no_space(unit: &str) -> bool {
    matches!(unit, "°" | "′" | "″")
}

fn superscript(power: i64) -> String {
    power
        .to_string()
        .chars()
        .filter_map(|c| match c {
            '-' => Some('⁻'),
            d => d
                .to_digit(10)
                .map(|d| ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'][d as usize]),
        })
        .collect()
}

/// 7790 as 7,790: commas between groups of three from four digits on, in the whole part only.
pub(crate) fn group_digits(number: &str) -> String {
    let (whole, rest) = match number.find('.') {
        Some(at) => (&number[..at], Some(&number[at..])),
        None => (number, None),
    };
    let grouped = if whole.encode_utf16().count() >= 4 {
        group_trailing_digits(whole)
    } else {
        whole.to_owned()
    };
    format!("{grouped}{}", rest.unwrap_or(""))
}

/// JS's `/\B(?=(\d{3})+$)/g`: commas go within the run of digits at the end, every three from the
/// right, and before the run only after a word character.
fn group_trailing_digits(whole: &str) -> String {
    let digits = whole.bytes().rev().take_while(u8::is_ascii_digit).count();
    let (head, tail) = whole.split_at(whole.len() - digits);
    let mut out = head.to_owned();
    // \B: no comma straight after a non-word character (JS's ASCII \w)
    let after_word = head
        .chars()
        .last()
        .is_some_and(|h| h.is_ascii_alphanumeric() || h == '_');
    for (i, c) in tail.chars().enumerate() {
        if (i > 0 || after_word) && (tail.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A siunitx number as typed text and as Typst maths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SiNumber {
    pub text: String,
    pub maths: String,
    /// The text needs maths itself (a power of ten).
    pub power: bool,
    pub uncertain: bool,
}

static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"^([-+±∓]?)\s*(\d*[.,]?\d+)(?:\s*([±∓])\s*(\d*[.,]?\d+))?(?:\s*(?:[eE]|\\times\s*10\^)\s*\{?\s*([-+]?\d+)\s*\}?)?$",
    )
});
static PM: LazyLock<Regex> = LazyLock::new(|| regex(r"\\pm\b|\+-"));
static MP: LazyLock<Regex> = LazyLock::new(|| regex(r"\\mp\b"));
static SPACES: LazyLock<Regex> = LazyLock::new(|| regex(r"\\,|~|\s+"));

/// A siunitx number as typed text and as Typst maths, or None when siunitx wouldn't read it.
/// `\pm 15` is ±15, `1.2 \pm 0.1` is 1.2~±~0.1 and `47e3` is $47 times 10^3$. In maths a number of
/// four or more digits keeps its commas as text, where maths would space them.
pub(crate) fn si_number(source: &str) -> Option<SiNumber> {
    let text = PM.replace_all(source, "±");
    let text = MP.replace_all(&text, "∓");
    let text = SPACES.replace_all(&text, " ");
    let m = NUMBER.captures(text.trim())?;
    let sign = m.get(1).map_or("", |g| g.as_str());
    let mantissa = &m[2];
    let pm = m.get(3).map(|g| g.as_str());
    let uncertainty = m.get(4).map_or("", |g| g.as_str());
    let digits = |n: &str| {
        let n = n.replacen(',', ".", 1);
        let n = if n.starts_with('.') {
            format!("0{n}")
        } else {
            n
        };
        group_digits(&n)
    };
    let in_maths = |n: &str| {
        let d = digits(n);
        if d.contains(',') {
            format!("#[{d}]")
        } else {
            d
        }
    };
    let mut out = format!("{sign}{}", digits(mantissa));
    if let Some(pm) = pm {
        let _ = write!(out, "~{pm}~{}", digits(uncertainty));
    }
    let maths_sign = match sign {
        "±" => "plus.minus ",
        "∓" => "minus.plus ",
        s => s,
    };
    let mut inside = format!("{maths_sign}{}", in_maths(mantissa));
    if let Some(pm) = pm {
        let word = if pm == "±" {
            "plus.minus"
        } else {
            "minus.plus"
        };
        let _ = write!(inside, " {word} {}", in_maths(uncertainty));
    }
    if let Some(exponent) = m.get(5) {
        let power = exponent.as_str().parse::<i64>().ok()?.to_string();
        let power = if power.len() > 1 {
            format!("({power})")
        } else {
            power
        };
        let base = if pm.is_some() {
            format!("({inside})")
        } else {
            inside
        };
        let inside = format!("{base} times 10^{power}");
        return Some(SiNumber {
            text: format!("${inside}$"),
            maths: inside,
            power: true,
            uncertain: pm.is_some(),
        });
    }
    Some(SiNumber {
        text: out,
        maths: inside,
        power: false,
        uncertain: pm.is_some(),
    })
}

static UNIT_TOKEN: LazyLock<Regex> =
    LazyLock::new(|| regex(r"\\([A-Za-z]+)\s*(?:\{([^{}]*)\})?|(\S)"));
static LOOSE: LazyLock<Regex> = LazyLock::new(|| regex(r"\s+|~"));

struct Unit {
    symbol: String,
    power: i64,
}

/// The symbol of a siunitx unit: `\kilo\watt\hour` is kWh, `\volt\per\micro\second` is V/µs and
/// `\per\kelvin` K⁻¹. Units written as letters (kg.m/s) stay as they are. None when a macro isn't
/// one siunitx has.
pub(crate) fn si_unit(source: &str) -> Option<String> {
    let text = source.trim();
    if !text.contains('\\') {
        let out = LOOSE.replace_all(text, "").replace('.', "·");
        return (!out.is_empty()).then_some(out);
    }
    let mut above: Vec<Unit> = Vec::new();
    let mut below: Vec<Unit> = Vec::new();
    let mut prefix = String::new();
    let mut pending = 0i64;
    let mut per = false;
    // which list holds the last unit, for \squared after it
    let mut last: Option<bool> = None;
    for m in UNIT_TOKEN.captures_iter(text) {
        if m.get(3).is_some() {
            return None;
        }
        let name = &m[1];
        let arg = m.get(2).map_or("", |g| g.as_str());
        let integer = |a: &str| a.trim().parse::<i64>().ok();
        if name == "per" {
            per = true;
        } else if matches!(name, "square" | "cubic" | "raiseto") {
            pending = match name {
                "square" => 2,
                "cubic" => 3,
                _ => integer(arg)?,
            };
        } else if let Some(p) = lookup(PREFIXES, name) {
            prefix.push_str(p);
        } else if let Some(u) = lookup(UNITS, name) {
            let unit = Unit {
                symbol: format!("{prefix}{u}"),
                power: if pending == 0 { 1 } else { pending },
            };
            if per { &mut below } else { &mut above }.push(unit);
            last = Some(per);
            prefix.clear();
            pending = 0;
            per = false;
        } else if matches!(name, "squared" | "cubed" | "tothe") && last.is_some() {
            let power = match name {
                "squared" => 2,
                "cubed" => 3,
                _ => integer(arg)?,
            };
            let target = if last == Some(true) {
                &mut below
            } else {
                &mut above
            };
            if let Some(unit) = target.last_mut() {
                unit.power = power;
            }
        } else {
            return None;
        }
    }
    if !prefix.is_empty() || (above.is_empty() && below.is_empty()) {
        return None;
    }
    let write = |u: &Unit, sign: i64| {
        let p = u.power * sign;
        if p == 1 {
            u.symbol.clone()
        } else {
            format!("{}{}", u.symbol, superscript(p))
        }
    };
    if above.is_empty() {
        return Some(joined(
            &below.iter().map(|u| write(u, -1)).collect::<Vec<_>>(),
        ));
    }
    let top = joined(&above.iter().map(|u| write(u, 1)).collect::<Vec<_>>());
    if below.is_empty() {
        return Some(top);
    }
    if below.len() == 1 {
        return Some(format!("{top}/{}", write(&below[0], 1)));
    }
    let bottom: Vec<String> = below.iter().map(|u| write(u, 1)).collect();
    Some(format!("{top}/({})", bottom.join("·")))
}

/// A quantity as typed text and as Typst maths: `4.7~kΩ` and `4.7 thin "kΩ"`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Quantity {
    pub text: String,
    pub maths: String,
}

/// A quantity as `TYPST_STYLE.md` writes one in prose and in an equation; ±15~V, (1.2~±~0.1)~m and
/// 22.5° too. None when either part isn't siunitx's.
pub(crate) fn si_quantity(number: &str, unit: &str) -> Option<Quantity> {
    let n = si_number(number)?;
    let u = si_unit(unit)?;
    let bracket = n.uncertain && !n.power;
    let value = if bracket {
        format!("({})", n.text)
    } else {
        n.text
    };
    let inside = if bracket {
        format!("({})", n.maths)
    } else {
        n.maths
    };
    let (gap, thin) = if no_space(&u) {
        ("", "")
    } else {
        ("~", " thin ")
    };
    Some(Quantity {
        text: format!("{value}{gap}{u}"),
        maths: format!("{inside}{thin}{}", json_string(&u)),
    })
}

/// Units multiplied: run together where that reads back as the same units (kWh), else with a dot
/// between them (m·s, since ms is a millisecond).
fn joined(units: &[String]) -> String {
    let run = units.concat();
    let same = symbol_run(&run).is_some_and(|read| {
        read.len() == units.len()
            && units.iter().zip(&read).all(|(unit, read)| {
                symbol_run(unit).is_some_and(|one| matches!(&one[..], [one] if one == read))
            })
    });
    if same { run } else { units.join("·") }
}

/// `\ang`'s argument as typed text: 22.5° or 1°2′3″ (in maths too, as text).
pub(crate) fn si_angle(source: &str) -> Option<String> {
    let parts: Vec<&str> = source.split(';').map(str::trim).collect();
    if parts.len() > 3
        || parts
            .iter()
            .any(|p| !p.is_empty() && si_number(p).is_none())
    {
        return None;
    }
    let marks = ['°', '′', '″'];
    Some(
        parts
            .iter()
            .enumerate()
            .map(|(i, p)| match si_number(p) {
                Some(n) if !p.is_empty() => format!("{}{}", n.text, marks[i]),
                _ => String::new(),
            })
            .collect(),
    )
}

// ─── Typed units back to siunitx ───

/// Each symbol's macro, the first spelling winning (metre, not meter), longest symbols first.
fn symbol_table(
    table: &[(&'static str, &'static str)],
    skip: &[&str],
) -> Vec<(&'static str, &'static str)> {
    let mut out: Vec<(&'static str, &'static str)> = Vec::new();
    for &(name, symbol) in table {
        if skip.contains(&name) {
            continue;
        }
        // a JS Map keeps the first key's place and the last value
        match out.iter_mut().find(|(s, _)| *s == symbol) {
            Some(slot) => slot.1 = name,
            None => out.push((symbol, name)),
        }
    }
    out.sort_by_key(|(s, _)| std::cmp::Reverse(s.encode_utf16().count()));
    out
}

static UNIT_SYMBOLS: LazyLock<Vec<(&str, &str)>> = LazyLock::new(|| {
    symbol_table(
        UNITS,
        &["meter", "liter", "bel", "degree", "arcminute", "arcsecond"],
    )
});
static PREFIX_SYMBOLS: LazyLock<Vec<(&str, &str)>> = LazyLock::new(|| {
    let mut out = symbol_table(PREFIXES, &["deka"]);
    out.push(("μ", "micro"));
    out
});

#[derive(PartialEq)]
struct Symbol {
    prefix: &'static str,
    unit: &'static str,
    power: i64,
}

/// JS string length (UTF-16 units), which the longest match compares.
fn js_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// The units people write with nothing between them. Any others need a dot or a power there, or
/// words read as units: bits, mins.
const RUN_TOGETHER: [(&str, &str); 5] = [
    ("watt", "hour"),
    ("ampere", "hour"),
    ("volt", "ampere"),
    ("newton", "metre"),
    ("pascal", "second"),
];

/// A run of unit symbols (kWh, µs², K⁻¹) by longest match, whole symbols first; None if one
/// doesn't read.
fn symbol_run(run: &str) -> Option<Vec<Symbol>> {
    let mut out: Vec<Symbol> = Vec::new();
    let mut i = 0;
    let mut dot = false;
    while i < run.len() {
        let rest = &run[i..];
        if rest.starts_with('·') || rest.starts_with('⋅') {
            dot = true;
            i += rest.chars().next().map_or(1, char::len_utf8);
            continue;
        }
        // (length in JS units, bytes, prefix, unit)
        let mut best: Option<(usize, usize, &'static str, &'static str)> = None;
        for &(symbol, unit) in UNIT_SYMBOLS.iter() {
            if rest.starts_with(symbol) && best.is_none_or(|b| js_len(symbol) > b.0) {
                best = Some((js_len(symbol), symbol.len(), "", unit));
            }
        }
        for &(psymbol, prefix) in PREFIX_SYMBOLS.iter() {
            let Some(after) = rest.strip_prefix(psymbol) else {
                continue;
            };
            for &(symbol, unit) in UNIT_SYMBOLS.iter() {
                let len = js_len(psymbol) + js_len(symbol);
                if after.starts_with(symbol) && best.is_none_or(|b| len > b.0) {
                    best = Some((len, psymbol.len() + symbol.len(), prefix, unit));
                }
            }
        }
        let (_, bytes, prefix, unit) = best?;
        if let Some(before) = out.last().filter(|before| !dot && before.power == 1)
            && !(prefix.is_empty() && RUN_TOGETHER.contains(&(before.unit, unit)))
        {
            return None;
        }
        dot = false;
        i += bytes;
        let rest = &run[i..];
        let minus = rest.starts_with('⁻');
        let after_minus = if minus {
            &rest['⁻'.len_utf8()..]
        } else {
            rest
        };
        let mut digits = String::new();
        let mut bytes = 0;
        for c in after_minus.chars() {
            let Some(d) = "⁰¹²³⁴⁵⁶⁷⁸⁹".chars().position(|s| s == c) else {
                break;
            };
            digits.push_str(&d.to_string());
            bytes += c.len_utf8();
        }
        let power = if digits.is_empty() {
            1
        } else {
            i += bytes + if minus { '⁻'.len_utf8() } else { 0 };
            let n: i64 = digits.parse().ok()?;
            if minus { -n } else { n }
        };
        out.push(Symbol {
            prefix,
            unit,
            power,
        });
    }
    (!out.is_empty()).then_some(out)
}

/// A typed unit (kΩ, V/µs, m/s², J/(kg·K), K⁻¹) as siunitx macros, or None when it isn't one.
pub(crate) fn typed_unit(text: &str) -> Option<String> {
    let parts: Vec<&str> = text.split('/').collect();
    if parts.len() > 2 {
        return None;
    }
    let top = parts[0];
    let bottom = parts.get(1).copied().unwrap_or("");
    let above = if top.is_empty() {
        Vec::new()
    } else {
        symbol_run(top)?
    };
    let bottom = bottom
        .strip_prefix('(')
        .and_then(|b| b.strip_suffix(')'))
        .unwrap_or(bottom);
    let below = if bottom.is_empty() {
        Vec::new()
    } else {
        symbol_run(bottom)?
    };
    if above.is_empty() && below.is_empty() {
        return None;
    }
    let write = |s: &Symbol, per: bool| {
        let p = s.power.abs();
        let mut out = String::new();
        if per || s.power < 0 {
            out.push_str("\\per");
        }
        if !s.prefix.is_empty() {
            out.push('\\');
            out.push_str(s.prefix);
        }
        out.push('\\');
        out.push_str(s.unit);
        match p {
            1 => {}
            2 => out.push_str("\\squared"),
            3 => out.push_str("\\cubed"),
            _ => {
                let _ = write!(out, "\\tothe{{{p}}}");
            }
        }
        out
    };
    Some(
        above
            .iter()
            .map(|s| write(s, false))
            .chain(below.iter().map(|s| write(s, true)))
            .collect(),
    )
}

static TYPED_NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"^\(?\s*([-+±∓])?\s*(\d{1,3}(?:,\d{3})+|\d+)(\.\d+)?(?:\s*(±|plus\.minus)\s*(\d+(?:\.\d+)?))?\s*\)?(?:\s*(?:times|×)\s*10\s*\^\s*\(?\s*([-−]?\d+)\s*\)?)?$",
    )
});
static TYPED_SPACE: LazyLock<Regex> = LazyLock::new(|| regex(r"~|\s+|thin"));

/// A typed number (4.7, -5.4, ±15, 7,790, 1.2~±~0.1, 47 times 10^3) as siunitx reads one, or None.
pub(crate) fn typed_number(text: &str) -> Option<String> {
    let t = text.replace(['−', '–'], "-");
    let t = TYPED_SPACE.replace_all(&t, " ");
    let m = TYPED_NUMBER.captures(t.trim())?;
    let sign = match m.get(1).map_or("", |g| g.as_str()) {
        "±" => "\\pm ",
        "∓" => "\\mp ",
        s => s,
    };
    let mut out = format!(
        "{sign}{}{}",
        m[2].replace(',', ""),
        m.get(3).map_or("", |g| g.as_str())
    );
    if m.get(4).is_some() {
        let _ = write!(out, " \\pm {}", &m[5]);
    }
    if let Some(e) = m.get(6) {
        let _ = write!(out, "e{}", e.as_str().replacen('−', "-", 1));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: &str, u: &str) -> Option<Quantity> {
        si_quantity(n, u)
    }
    fn text(n: &str, u: &str) -> String {
        q(n, u).unwrap().text
    }

    // 2.8's convert.test.js: 'siunitx quantities become the typed units of TYPST_STYLE.md, in
    // prose and in maths'
    #[test]
    fn siunitx_quantities_become_typed_units() {
        assert_eq!(
            q("4.7", "\\kilo\\ohm"),
            Some(Quantity {
                text: "4.7~kΩ".into(),
                maths: "4.7 thin \"kΩ\"".into()
            })
        );
        assert_eq!(text("13", "\\volt\\per\\micro\\second"), "13~V/µs");
        assert_eq!(text("0.004", "\\per\\kelvin"), "0.004~K⁻¹");
        assert_eq!(text("\\pm 15", "\\volt"), "±15~V");
        assert_eq!(
            q("1.2 \\pm 0.1", "\\metre"),
            Some(Quantity {
                text: "(1.2~±~0.1)~m".into(),
                maths: "(1.2 plus.minus 0.1) thin \"m\"".into()
            })
        );
        assert_eq!(
            q("47e3", "\\ohm"),
            Some(Quantity {
                text: "$47 times 10^3$~Ω".into(),
                maths: "47 times 10^3 thin \"Ω\"".into()
            })
        );
        assert_eq!(text("3.3e-9", "\\farad"), "$3.3 times 10^(-9)$~F");
        assert_eq!(text("65", "\\degreeCelsius"), "65~°C");
        assert_eq!(text("19.0", "\\percent"), "19.0~%");
        assert_eq!(text("9.81", "\\metre\\per\\second\\squared"), "9.81~m/s²");
        assert_eq!(text("7790", "\\kilo\\watt\\hour"), "7,790~kWh");
        assert_eq!(
            text("1", "\\joule\\per\\kilogram\\per\\kelvin"),
            "1~J/(kg·K)"
        );
        assert_eq!(text("22.5", "\\degree"), "22.5°");
        assert_eq!(
            q("1", "\\notaunit"),
            None,
            "an unknown unit is left to pandoc"
        );
        let n = |s: &str| si_number(s).unwrap();
        assert_eq!(
            [
                n("7790").text,
                n("7790").maths,
                n("12345.678").text,
                n("-5.4").text
            ],
            ["7,790", "#[7,790]", "12,345.678", "-5.4"]
        );
        assert_eq!(si_angle("22.5").as_deref(), Some("22.5°"));
        assert_eq!(si_angle("1;2;3").as_deref(), Some("1°2′3″"));
        assert_eq!(si_unit("\\hertz").as_deref(), Some("Hz"));
        assert_eq!(si_unit("kg.m/s").as_deref(), Some("kg·m/s"));
    }

    // 2.8's convert.test.js: 'typed units back to siunitx, by longest match of the symbols'
    #[test]
    fn typed_units_back_to_siunitx() {
        let units: Vec<Option<String>> = [
            "kΩ",
            "V/µs",
            "K⁻¹",
            "m/s²",
            "J/(kg·K)",
            "kWh",
            "dB",
            "ms",
            "min",
            "kinds",
        ]
        .iter()
        .map(|u| typed_unit(u))
        .collect();
        let want = [
            Some("\\kilo\\ohm"),
            Some("\\volt\\per\\micro\\second"),
            Some("\\per\\kelvin"),
            Some("\\metre\\per\\second\\squared"),
            Some("\\joule\\per\\kilogram\\per\\kelvin"),
            Some("\\kilo\\watt\\hour"),
            Some("\\decibel"),
            Some("\\milli\\second"),
            Some("\\minute"),
            None,
        ];
        assert_eq!(units, want.map(|w| w.map(str::to_owned)));
        let numbers: Vec<Option<String>> = [
            "4.7",
            "±15",
            "7,790",
            "(1.2~±~0.1)",
            "47 times 10^3",
            "3.3 times 10^(-9)",
            "x",
        ]
        .iter()
        .map(|n| typed_number(n))
        .collect();
        let want = [
            Some("4.7"),
            Some("\\pm 15"),
            Some("7790"),
            Some("1.2 \\pm 0.1"),
            Some("47e3"),
            Some("3.3e-9"),
            None,
        ];
        assert_eq!(numbers, want.map(|w| w.map(str::to_owned)));
    }

    #[test]
    fn groups_and_powers() {
        assert_eq!(group_digits("-7790"), "-7,790");
        assert_eq!(group_digits("123"), "123");
        assert_eq!(group_digits("1234567.891"), "1,234,567.891");
        assert_eq!(typed_unit("m²").as_deref(), Some("\\metre\\squared"));
        assert_eq!(
            typed_unit("s⁻¹²").as_deref(),
            Some("\\per\\second\\tothe{12}")
        );
    }
}
