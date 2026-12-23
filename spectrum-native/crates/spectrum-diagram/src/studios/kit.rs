//! What the Structures & Mechanics and Maths & Geometry studios share (session 9d): points in the
//! drawing's own units with y up, numbers as 2.8's JavaScript wrote them (`toPrecision`,
//! `toFixed`, three decimals in code), colours as typed, and the labels kept clear of the drawing
//! ([`labels`]).

#![allow(
    clippy::many_single_char_names,
    clippy::similar_names,
    clippy::manual_midpoint,
    reason = "the formulae keep the letters and the arithmetic 2.8's code gives them"
)]

pub(crate) mod handwork;
mod jsmath;
pub(crate) mod labels;

pub(crate) use jsmath::{js_atan2, js_hypot};

use crate::format::{js_number, js_round};
use crate::scene::Paint;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt::Write;

/// A point in the drawing's units (or cm in a picture), y up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct P {
    pub x: f64,
    pub y: f64,
}

impl P {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn dist(self, other: Self) -> f64 {
        js_hypot(self.x - other.x, self.y - other.y)
    }

    #[must_use]
    pub fn plus(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }

    #[must_use]
    pub fn minus(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }

    #[must_use]
    pub fn times(self, k: f64) -> Self {
        Self::new(self.x * k, self.y * k)
    }

    /// `{ x, y }` read from a model; anything missing is 0.
    pub fn of(value: &Value) -> Self {
        let n = |key: &str| value.get(key).and_then(Value::as_f64).unwrap_or(0.);
        Self::new(n("x"), n("y"))
    }
}

/// A length or coordinate for TikZ: at most three decimals, no trailing zeros, never "-0"
/// (2.8's `num`).
pub(crate) fn num(value: f64) -> String {
    let rounded = js_round(value * 1000.) / 1000.;
    js_number(if rounded == 0. { 0. } else { rounded })
}

/// A point as a TikZ coordinate: `(1.5,-0.25)`.
pub(crate) fn at(p: P) -> String {
    format!("({},{})", num(p.x), num(p.y))
}

/// A number's digits exactly as its double holds them: the significant digits and the power of
/// ten of the first (`1234.5` is `12345…`, 3).
fn exact_digits(magnitude: f64) -> (Vec<u8>, i32) {
    let text = format!("{magnitude:.800e}");
    let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
    let digits = mantissa
        .bytes()
        .filter(u8::is_ascii_digit)
        .map(|b| b - b'0')
        .collect();
    (digits, exponent.parse().unwrap_or(0))
}

/// The first `keep` digits rounded as JavaScript rounds (a half goes up in size), back as a number.
fn rounded(negative: bool, digits: &[u8], exponent: i32, keep: usize) -> f64 {
    let mut kept = digits.get(..keep).unwrap_or(digits).to_vec();
    let mut exponent = exponent;
    if digits.get(keep).is_some_and(|d| *d >= 5) {
        let mut ix = kept.len();
        loop {
            if ix == 0 {
                kept.insert(0, 1);
                kept.pop();
                exponent += 1;
                break;
            }
            ix -= 1;
            if kept[ix] == 9 {
                kept[ix] = 0;
            } else {
                kept[ix] += 1;
                break;
            }
        }
    }
    let mut text = String::with_capacity(kept.len() + 8);
    if negative {
        text.push('-');
    }
    for (ix, digit) in kept.iter().enumerate() {
        text.push(char::from(b'0' + digit));
        if ix == 0 {
            text.push('.');
        }
    }
    let _ = write!(text, "e{exponent}");
    text.parse().unwrap_or(0.)
}

/// `Number(value.toPrecision(figures))`.
pub(crate) fn to_precision(value: f64, figures: usize) -> f64 {
    if value == 0. || !value.is_finite() || figures == 0 {
        return value;
    }
    let (digits, exponent) = exact_digits(value.abs());
    rounded(value < 0., &digits, exponent, figures)
}

/// `Number(value.toFixed(places))`.
pub(crate) fn to_fixed(value: f64, places: i32) -> f64 {
    if value == 0. || !value.is_finite() {
        return value;
    }
    let (digits, exponent) = exact_digits(value.abs());
    let keep = exponent + 1 + places;
    let magnitude = match usize::try_from(keep) {
        Ok(0) => {
            // nothing kept: a half or more of the last place is one of it
            if digits.first().is_some_and(|d| *d >= 5) {
                format!("1e{}", -places).parse().unwrap_or(0.)
            } else {
                0.
            }
        }
        Ok(keep) => rounded(false, &digits, exponent, keep),
        Err(_) => 0.,
    };
    if value < 0. { -magnitude } else { magnitude }
}

/// A value to some significant figures, as 2.8's `formatValue` writes it: `24`, `-0.125`, `0`.
pub(crate) fn format_value(value: f64, figures: usize) -> String {
    if value.abs() < 1e-12 {
        return "0".into();
    }
    js_number(to_precision(value, figures))
}

/// Text typed into a field, made safe to write into TeX (2.8's `escapeTex`): each of `chars` not
/// already escaped gets its backslash. A % is escaped everywhere, as TeX reads one as a comment
/// even in maths; the others only outside `$…$`, where maths uses them.
pub(crate) fn escape_tex(text: &str, chars: &str) -> String {
    let in_maths = if chars.contains('%') { "%" } else { "" };
    let mut out = String::with_capacity(text.len() + 4);
    let escape = |part: &str, set: &str, out: &mut String| {
        let mut slashes = 0usize;
        for c in part.chars() {
            if c == '\\' {
                slashes += 1;
            } else {
                if set.contains(c) && slashes.is_multiple_of(2) {
                    out.push('\\');
                }
                slashes = 0;
            }
            out.push(c);
        }
    };
    // the parts outside and inside $…$ in turn
    let mut rest = text;
    loop {
        let maths = rest.find('$').and_then(|open| {
            let close = rest[open + 1..].find('$')?;
            Some((open, open + 1 + close + 1))
        });
        let Some((open, end)) = maths else {
            escape(rest, chars, &mut out);
            return out;
        };
        escape(&rest[..open], chars, &mut out);
        escape(&rest[open..end], in_maths, &mut out);
        rest = &rest[end..];
    }
}

const fn greek(c: char) -> bool {
    matches!(c, '\u{370}'..='\u{3ff}' | '\u{1f00}'..='\u{1fff}')
}

/// A letter or sign pdfLaTeX's fonts don't have as a character (Ω, θ, ≤, →), as the command that prints
/// it: `\ensuremath{\Omega}`, which text and maths both take. A Greek word stays as typed, for a
/// document that is set in Greek.
pub(crate) fn with_signs(text: &str) -> String {
    if text.is_ascii() {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while at < chars.len() {
        let run = chars[at..].iter().take_while(|c| greek(**c)).count();
        let end = at + run.max(1);
        for c in &chars[at..end] {
            match crate::draw::text::sign_name(*c).filter(|_| run <= 2) {
                Some(name) => out.extend(["\\ensuremath{\\", name, "}"]),
                None => out.push(*c),
            }
        }
        at = end;
    }
    out
}

/// [`with_signs`] undone: the signs as characters.
pub(crate) fn without_signs(written: &str) -> String {
    let mut out = String::with_capacity(written.len());
    let mut rest = written;
    while let Some((before, after)) = rest.split_once("\\ensuremath{\\") {
        out.push_str(before);
        let sign = after
            .split_once('}')
            .and_then(|(name, after)| Some((crate::draw::text::sign_of(name)?, after)));
        if let Some((sign, after)) = sign {
            out.push(sign);
            rest = after;
        } else {
            out.push_str("\\ensuremath{\\");
            rest = after;
        }
    }
    out + rest
}

/// A label as typed, safe to write between braces: what would end the group or the line early (a
/// bare `%`, `#` or `&`, a brace or `$` with no partner, a `\` with nothing after it) gets its
/// backslash, and a sign pdfLaTeX has no character for its command. TeX the label brings of its own is
/// left alone, so escaping twice changes nothing.
pub(crate) fn label_tex(text: &str) -> String {
    let text = &with_signs(text);
    let table = text.contains("\\begin{");
    let mut escape = Vec::new();
    let mut open = Vec::new();
    let mut dollar = None;
    let mut chars = text.char_indices();
    let mut ends_open = false;
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => ends_open = chars.next().is_none(),
            '%' | '#' => escape.push(i),
            '&' if !table => escape.push(i),
            '{' => open.push(i),
            '}' if open.pop().is_none() => escape.push(i),
            '$' => dollar = if dollar.is_some() { None } else { Some(i) },
            _ => {}
        }
    }
    escape.extend(open);
    escape.extend(dollar);
    let mut out = String::with_capacity(text.len() + escape.len() + 1);
    for (i, c) in text.char_indices() {
        if escape.contains(&i) {
            out.push('\\');
        }
        out.push(c);
    }
    if ends_open {
        out.push(' ');
    }
    out
}

/// A label as it was typed, from what [`label_tex`] wrote; TeX it wouldn't have written stays.
pub(crate) fn label_text(written: &str) -> String {
    let mut plain = String::with_capacity(written.len());
    let signs = without_signs(written);
    let mut chars = signs.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            plain.push(c);
        } else if chars.peek().is_none_or(|n| !"%#&{}$".contains(*n)) {
            plain.push(c);
            plain.extend(chars.next());
        }
    }
    if label_tex(&plain) == written {
        plain
    } else {
        written.to_owned()
    }
}

// ─── colours as typed: an xcolor name or mix (blue!15, red!30!yellow), or '#rrggbb' ───

/// xcolor's own colours (without dvipsnames), as RGB from 0 to 1.
const XCOLORS: [(&str, [f64; 3]); 19] = [
    ("red", [1., 0., 0.]),
    ("green", [0., 1., 0.]),
    ("blue", [0., 0., 1.]),
    ("cyan", [0., 1., 1.]),
    ("magenta", [1., 0., 1.]),
    ("yellow", [1., 1., 0.]),
    ("black", [0., 0., 0.]),
    ("white", [1., 1., 1.]),
    ("gray", [0.5, 0.5, 0.5]),
    ("darkgray", [0.25, 0.25, 0.25]),
    ("lightgray", [0.75, 0.75, 0.75]),
    ("brown", [0.75, 0.5, 0.25]),
    ("lime", [0.75, 1., 0.]),
    ("olive", [0.5, 0.5, 0.]),
    ("orange", [1., 0.5, 0.]),
    ("pink", [1., 0.75, 0.75]),
    ("purple", [0.75, 0., 0.25]),
    ("teal", [0., 0.5, 0.5]),
    ("violet", [0.5, 0., 0.5]),
];

/// The names xcolor's `dvipsnames` option adds, as RGB from 0 to 1. The app never writes one itself, as
/// a document may not load them; typed in the code, they are read and shown.
const DVIPS: [(&str, [f64; 3]); 68] = [
    ("GreenYellow", [0.85, 1., 0.31]),
    ("Yellow", [1., 1., 0.]),
    ("Goldenrod", [1., 0.9, 0.16]),
    ("Dandelion", [1., 0.71, 0.16]),
    ("Apricot", [1., 0.68, 0.48]),
    ("Peach", [1., 0.5, 0.3]),
    ("Melon", [1., 0.54, 0.5]),
    ("YellowOrange", [1., 0.58, 0.]),
    ("Orange", [1., 0.39, 0.13]),
    ("BurntOrange", [1., 0.49, 0.]),
    ("Bittersweet", [0.76, 0.01, 0.]),
    ("RedOrange", [1., 0.23, 0.13]),
    ("Mahogany", [0.65, 0., 0.]),
    ("Maroon", [0.68, 0., 0.]),
    ("BrickRed", [0.72, 0., 0.]),
    ("Red", [1., 0., 0.]),
    ("OrangeRed", [1., 0., 0.5]),
    ("RubineRed", [1., 0., 0.87]),
    ("WildStrawberry", [1., 0.04, 0.61]),
    ("Salmon", [1., 0.47, 0.62]),
    ("CarnationPink", [1., 0.37, 1.]),
    ("Magenta", [1., 0., 1.]),
    ("VioletRed", [1., 0.19, 1.]),
    ("Rhodamine", [1., 0.18, 1.]),
    ("Mulberry", [0.64, 0.08, 0.98]),
    ("RedViolet", [0.59, 0., 0.66]),
    ("Fuchsia", [0.45, 0.01, 0.92]),
    ("Lavender", [1., 0.52, 1.]),
    ("Thistle", [0.88, 0.41, 1.]),
    ("Orchid", [0.68, 0.36, 1.]),
    ("DarkOrchid", [0.6, 0.2, 0.8]),
    ("Purple", [0.55, 0.14, 1.]),
    ("Plum", [0.5, 0., 1.]),
    ("Violet", [0.21, 0.12, 1.]),
    ("RoyalPurple", [0.25, 0.1, 1.]),
    ("BlueViolet", [0.1, 0.05, 0.96]),
    ("Periwinkle", [0.43, 0.45, 1.]),
    ("CadetBlue", [0.38, 0.43, 0.77]),
    ("CornflowerBlue", [0.35, 0.87, 1.]),
    ("MidnightBlue", [0., 0.44, 0.57]),
    ("NavyBlue", [0.06, 0.46, 1.]),
    ("RoyalBlue", [0., 0.5, 1.]),
    ("Blue", [0., 0., 1.]),
    ("Cerulean", [0.06, 0.89, 1.]),
    ("Cyan", [0., 1., 1.]),
    ("ProcessBlue", [0.04, 1., 1.]),
    ("SkyBlue", [0.38, 1., 0.88]),
    ("Turquoise", [0.15, 1., 0.8]),
    ("TealBlue", [0.12, 0.98, 0.64]),
    ("Aquamarine", [0.18, 1., 0.7]),
    ("BlueGreen", [0.15, 1., 0.67]),
    ("Emerald", [0., 1., 0.5]),
    ("JungleGreen", [0.01, 1., 0.48]),
    ("SeaGreen", [0.31, 1., 0.5]),
    ("Green", [0., 1., 0.]),
    ("ForestGreen", [0., 0.88, 0.]),
    ("PineGreen", [0., 0.75, 0.16]),
    ("LimeGreen", [0.5, 1., 0.]),
    ("YellowGreen", [0.56, 1., 0.26]),
    ("SpringGreen", [0.74, 1., 0.24]),
    ("OliveGreen", [0., 0.6, 0.]),
    ("RawSienna", [0.55, 0., 0.]),
    ("Sepia", [0.3, 0., 0.]),
    ("Brown", [0.4, 0., 0.]),
    ("Tan", [0.86, 0.58, 0.44]),
    ("Gray", [0.5, 0.5, 0.5]), // LaTeX's own name
    ("Black", [0., 0., 0.]),
    ("White", [1., 1., 1.]),
];

/// A colour by its name as typed: those of dvipsnames start with a capital.
fn named(name: &str) -> Option<[f64; 3]> {
    DVIPS.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}

fn xcolor(name: &str) -> Option<[f64; 3]> {
    XCOLORS.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}

fn is_hex(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// A line without the spaces Typst's code doesn't read: those outside strings, markup and maths.
pub(crate) fn spaceless(line: &str) -> String {
    let (mut quote, mut markup, mut maths, mut escaped) = (false, 0_u32, false, false);
    let mut out = String::new();
    for c in line.trim().trim_end_matches(';').chars() {
        if c.is_whitespace() && !quote && markup == 0 && !maths {
            continue;
        }
        out.push(c);
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => quote = !quote,
            '[' if !quote => markup += 1,
            ']' if !quote => markup = markup.saturating_sub(1),
            '$' if !quote => maths = !maths,
            _ => {}
        }
    }
    out
}

/// A colour the code can write as it is: `#rrggbb`, or xcolor's own names with their mixes
/// (`blue!15`, `red!30!yellow`); never a name xcolor alone doesn't have, or a word that's no colour.
pub(crate) fn is_colour(value: &str) -> bool {
    is_colour_of(value, |name| xcolor(name).is_some())
}

/// A colour typed in the code: one of [`is_colour`]'s, or one with a dvipsnames name (`RoyalBlue`).
pub(crate) fn is_typed_colour(value: &str) -> bool {
    is_colour_of(value, |name| xcolor(name).or(named(name)).is_some())
}

fn is_colour_of(value: &str, known: impl Fn(&str) -> bool) -> bool {
    if is_hex(value) {
        return true;
    }
    // ^name(?:![0-9]{1,3}(?:\.[0-9]+)?(?:!name)?)*$
    let percent = |part: &str| {
        let (whole, decimals) = part
            .split_once('.')
            .map_or((part, None), |(w, d)| (w, Some(d)));
        (1..=3).contains(&whole.len())
            && whole.bytes().all(|b| b.is_ascii_digit())
            && decimals.is_none_or(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
    };
    value.split('!').enumerate().all(|(ix, part)| {
        if ix % 2 == 1 {
            percent(part)
        } else {
            known(part)
        }
    })
}

/// A colour as someone types it (`Red`, `1F4E9C`, `#abc`, `blue !15`), as it is kept; `None` when
/// it isn't one. Nothing typed is no colour of its own.
pub(crate) fn typed_colour(text: &str) -> Option<String> {
    let text: String = text.split_whitespace().collect::<String>().to_lowercase();
    if text.is_empty() || is_colour(&text) {
        return Some(text);
    }
    let digits = text.strip_prefix('#').unwrap_or(&text);
    let long = match digits.len() {
        3 => digits.chars().flat_map(|c| [c, c]).collect(),
        _ => digits.to_owned(),
    };
    Some(format!("#{long}")).filter(|hex| is_hex(hex))
}

/// `#rrggbb` as an xcolor colour written in place, so the picture needs no `\definecolor`.
pub(crate) fn latex_colour(hex: &str) -> String {
    let part = |at: usize| {
        hex.get(at..at + 2)
            .and_then(|h| u8::from_str_radix(h, 16).ok())
            .unwrap_or(0)
    };
    format!(
        "{{rgb,255:red,{};green,{};blue,{}}}",
        part(1),
        part(3),
        part(5)
    )
}

/// A colour for a TikZ option: an xcolor expression as typed, `#rrggbb` written in place.
pub(crate) fn tikz_colour(value: &str) -> String {
    if is_hex(value) {
        latex_colour(value)
    } else {
        value.to_owned()
    }
}

/// A colour for the canvas, worked out as xcolor does (2.8's `colourCss`): a mix with white
/// (`blue!15`) is that much of the colour in white. A name xcolor alone doesn't know is grey.
pub(crate) fn colour_paint(value: &str) -> Paint {
    if let Some(paint) = Paint::hex(value).filter(|_| is_hex(value)) {
        return paint;
    }
    let grey = [0.5, 0.5, 0.5];
    let known = |name: &str| named(name).or_else(|| xcolor(&name.to_lowercase()));
    let mut parts = value.split('!');
    let first = parts.next().unwrap_or_default();
    let rest: Vec<&str> = parts.collect();
    // the colour so far, and how much of it there is over white
    let mut rgb = known(first).unwrap_or(grey);
    let mut strength = if first == "white" { 0. } else { 1. };
    for pair in rest.chunks(2) {
        let p = pair[0].parse::<f64>().unwrap_or(0.).min(100.) / 100.;
        let other = pair.get(1).copied().unwrap_or("white");
        if other == "white" {
            strength *= p;
        } else {
            let second = known(other).unwrap_or(grey);
            for k in 0..3 {
                rgb[k] = p * (rgb[k] * strength + 1. - strength) + (1. - p) * second[k];
            }
            strength = 1.;
        }
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "0 to 255 by construction"
    )]
    let channel = |c: f64| js_round((c * strength + 1. - strength) * 255.).clamp(0., 255.) as u8;
    Paint::Rgb(channel(rgb[0]), channel(rgb[1]), channel(rgb[2]))
}

/// [`colour_paint`] as a Typst colour: Typst's own `green` isn't xcolor's.
pub(crate) fn typst_colour(value: &str) -> String {
    match colour_paint(value) {
        Paint::Rgb(r, g, b) => format!("rgb(\"#{r:02x}{g:02x}{b:02x}\")"),
        _ => "black".into(),
    }
}

// ─── a line's thickness and colour as options (2.8's vectors/code.ts, which Structures shares) ───

/// TikZ's own line widths by name.
pub(crate) const WIDTHS: [&str; 7] = [
    "ultra thin",
    "very thin",
    "thin",
    "semithick",
    "thick",
    "very thick",
    "ultra thick",
];

/// A line's thickness: one of TikZ's names, or a width in pt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Thickness {
    Named(String),
    Pt(f64),
}

impl Thickness {
    pub fn to_value(&self) -> Value {
        match self {
            Self::Named(name) => Value::from(name.as_str()),
            Self::Pt(width) => Value::from(*width),
        }
    }
}

/// A thickness read back: a TikZ name, or a width in pt up to 20.
pub(crate) fn as_thickness(raw: Option<&Value>) -> Option<Thickness> {
    match raw? {
        Value::String(name) if WIDTHS.contains(&name.as_str()) => {
            Some(Thickness::Named(name.clone()))
        }
        Value::Number(n) => n
            .as_f64()
            .filter(|w| *w > 0. && *w <= 20.)
            .map(Thickness::Pt),
        _ => None,
    }
}

/// A colour as an option: `blue!50` as it is, a picked one (`#rrggbb`) written in place; black,
/// TikZ's own, not at all.
pub(crate) fn colour_option(colour: Option<&str>, key: &str) -> String {
    match colour {
        None | Some("" | "black") => String::new(),
        Some(c) if c.starts_with('#') => format!("{key}={}", latex_colour(c)),
        Some(c) if key == "color" => c.to_owned(),
        Some(c) => format!("{key}={c}"),
    }
}

pub(crate) fn width_option(width: Option<&Thickness>) -> String {
    match width {
        None => String::new(),
        Some(Thickness::Pt(w)) => format!("line width={}pt", num(*w)),
        Some(Thickness::Named(name)) => name.clone(),
    }
}

/// Points along a cubic Bézier, both ends included (2.8's `cubicPoints`, 24 steps).
pub(crate) fn cubic_points(a: P, c1: P, c2: P, b: P, steps: u32) -> Vec<P> {
    (0..=steps)
        .map(|i| {
            let t = f64::from(i) / f64::from(steps);
            let (w0, w1, w2, w3) = (
                (1. - t).powi(3),
                3. * t * (1. - t).powi(2),
                3. * t * t * (1. - t),
                t.powi(3),
            );
            P::new(
                w0 * a.x + w1 * c1.x + w2 * c2.x + w3 * b.x,
                w0 * a.y + w1 * c1.y + w2 * c2.y + w3 * b.y,
            )
        })
        .collect()
}

/// JavaScript's `\s`.
pub(crate) fn js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_as_javascript_writes_them() {
        assert_eq!(num(-0.0001), "0");
        assert_eq!(num(0.1 + 0.2), "0.3");
        assert_eq!(num(-1.23456), "-1.235");
        assert_eq!(num(2.0005), "2.001");
        // toPrecision rounds the exact value, a half going up in size
        assert_eq!(format_value(2.5, 1), "3");
        assert_eq!(format_value(-2.5, 1), "-3");
        assert_eq!(format_value(0.15, 1), "0.1");
        assert_eq!(format_value(1.005, 3), "1");
        assert_eq!(format_value(24., 3), "24");
        assert_eq!(format_value(12.345_678, 4), "12.35");
        assert_eq!(format_value(99.96, 3), "100");
        assert_eq!(format_value(0.000_123_456, 3), "0.000123");
        assert_eq!(format_value(1234.5, 3), "1230");
        assert_eq!(format_value(1e-13, 3), "0");
        assert_eq!(format_value(1.234e-8, 2), "1.2e-8");
        assert_eq!(js_number(to_precision(2.999_999_999_999_999_6, 12)), "3");
        assert_eq!(js_number(to_fixed(4e-12, 9)), "0");
        assert_eq!(js_number(to_fixed(0.000_000_000_5, 9)), "1e-9");
        assert_eq!(js_number(to_fixed(-1.234_567_890_15, 9)), "-1.23456789");
        assert_eq!(js_number(to_fixed(2.5, 0)), "3");
        assert_eq!(js_number(to_fixed(0.4, 0)), "0");
        assert_eq!(js_number(to_fixed(123.456, 1)), "123.5");
    }

    #[test]
    fn colours_as_typed() {
        for good in ["blue!15", "red!30!yellow", "#1a2B3c", "black", "teal!12.5"] {
            assert!(is_colour(good), "{good}");
        }
        for bad in ["RoyalBlue", "thick", "blue!", "blue!1000", "#12345", ""] {
            assert!(!is_colour(bad), "{bad}");
        }
        for (typed, kept) in [
            (" Red ", "red"),
            ("1F4E9C", "#1f4e9c"),
            ("#abc", "#aabbcc"),
            ("blue !15", "blue!15"),
            ("", ""),
        ] {
            assert_eq!(typed_colour(typed).as_deref(), Some(kept), "{typed}");
        }
        for bad in ["RoyalBlue", "#12", "#ggg", "12345é"] {
            assert_eq!(typed_colour(bad), None, "{bad}");
        }
        assert_eq!(tikz_colour("#ff8000"), "{rgb,255:red,255;green,128;blue,0}");
        assert_eq!(tikz_colour("blue!15"), "blue!15");
        assert_eq!(colour_paint("blue!15"), Paint::Rgb(217, 217, 255));
        assert_eq!(colour_paint("red!30!yellow"), Paint::Rgb(255, 179, 0));
        assert_eq!(colour_paint("nonsense"), Paint::Rgb(128, 128, 128));
        assert_eq!(colour_option(Some("black"), "color"), "");
        assert_eq!(colour_option(Some("blue!50"), "color"), "blue!50");
        assert_eq!(colour_option(Some("blue!50"), "fill"), "fill=blue!50");
        assert_eq!(
            colour_option(Some("#000000"), "color"),
            "color={rgb,255:red,0;green,0;blue,0}"
        );
        assert_eq!(
            width_option(Some(&Thickness::Pt(1.25))),
            "line width=1.25pt"
        );
        assert_eq!(
            width_option(as_thickness(Some(&Value::from("thick"))).as_ref()),
            "thick"
        );
        assert_eq!(as_thickness(Some(&Value::from(25))), None);
    }

    #[test]
    fn text_is_escaped_as_2_8_escaped_it() {
        assert_eq!(escape_tex("50% of $a%b$", "%"), "50\\% of $a\\%b$");
        assert_eq!(escape_tex("a\\%b", "%"), "a\\%b");
        assert_eq!(escape_tex("a\\\\%b", "%"), "a\\\\\\%b");
        assert_eq!(escape_tex("R&D $x_1$ a_b", "%&#_"), "R\\&D $x_1$ a\\_b");
    }

    #[test]
    fn a_label_never_ends_its_own_braces_and_reads_back() {
        for (typed, written) in [
            ("±5%", "±5\\%"),
            ("R#1 & R#2", "R\\#1 \\& R\\#2"),
            ("$50% & x_1$", "$50\\% \\& x_1$"),
            ("R {x", "R \\{x"),
            ("a } b {c}", "a \\} b {c}"),
            ("$5 each", "\\$5 each"),
            ("C:\\", "C:\\ "),
            ("\\frac{a}{b}", "\\frac{a}{b}"),
            ("50\\%", "50\\%"),
            // pdfLaTeX has no character for these (B-314)
            (
                "R ≈ 10 Ω?",
                "R \\ensuremath{\\approx} 10 \\ensuremath{\\Omega}?",
            ),
            ("$k\u{2126}$", "$k\\ensuremath{\\Omega}$"),
            ("θμ", "\\ensuremath{\\theta}\\ensuremath{\\mu}"),
            ("Ταχύτητα → 90°", "Ταχύτητα \\ensuremath{\\to} 90°"),
            (
                "$\\begin{matrix}a & b\\end{matrix}$",
                "$\\begin{matrix}a & b\\end{matrix}$",
            ),
        ] {
            assert_eq!(label_tex(typed), written, "{typed}");
            assert_eq!(label_tex(written), written, "{typed}");
            assert_eq!(label_tex(&label_text(written)), written, "{typed}");
        }
        assert_eq!(label_text("R\\#1 \\{x"), "R#1 {x");
        assert_eq!(label_text("5\\%\\ensuremath{\\Omega}"), "5%Ω");
        assert_eq!(label_text("\\ensuremath{\\foo}"), "\\ensuremath{\\foo}");
        assert_eq!(label_text("$\\{1, 2\\}$"), "$\\{1, 2\\}$");
    }
}
