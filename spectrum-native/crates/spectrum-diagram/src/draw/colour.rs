//! Colours as a drawing keeps them (2.8's `modes/shared.ts`): an xcolor name or mix as typed
//! (`blue!15`, `red!30!yellow`), or `#rrggbb` from the colour well. The code writes them for TikZ,
//! and the canvas works them out as xcolor does.

use crate::scene::Paint;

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

fn xcolor(name: &str) -> Option<[f64; 3]> {
    XCOLORS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, rgb)| *rgb)
}

/// `#rrggbb` as its three bytes.
fn hex(value: &str) -> Option<[u8; 3]> {
    let digits = value.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// A colour the code can write as it is: `#rrggbb`, or xcolor's own names with their mixes
/// (`blue!15`, `red!30!yellow`); never a name xcolor alone doesn't have (`RoyalBlue` needs
/// dvipsnames) or a word that's no colour (`thick`).
pub fn is_colour(value: &str) -> bool {
    if hex(value).is_some() {
        return true;
    }
    value.split('!').enumerate().all(|(i, part)| {
        if i % 2 == 0 {
            xcolor(part).is_some()
        } else {
            // a share: up to three digits, and a fraction
            let (whole, fraction) = part.split_once('.').unwrap_or((part, "0"));
            (1..=3).contains(&whole.len())
                && whole.bytes().all(|b| b.is_ascii_digit())
                && !fraction.is_empty()
                && fraction.bytes().all(|b| b.is_ascii_digit())
        }
    })
}

/// A colour for a TikZ option: an xcolor expression as typed, `#rrggbb` written in place as
/// `{rgb,255:red,…;green,…;blue,…}`.
pub fn tikz_colour(value: &str) -> String {
    match hex(value) {
        Some([r, g, b]) => format!("{{rgb,255:red,{r};green,{g};blue,{b}}}"),
        None => value.to_owned(),
    }
}

/// What [`tikz_colour`] wrote, back as the drawing keeps it.
pub fn from_tikz(value: &str) -> Option<String> {
    let Some(rgb) = value
        .strip_prefix("{rgb,255:red,")
        .and_then(|rest| rest.strip_suffix('}'))
    else {
        return (!value.is_empty() && !value.contains(['{', '}', '[', ']', ',', '=']))
            .then(|| value.to_owned());
    };
    let (r, rest) = rgb.split_once(";green,")?;
    let (g, b) = rest.split_once(";blue,")?;
    let [r, g, b] = [r, g, b].map(|n| n.parse::<u8>().ok());
    Some(format!("#{:02x}{:02x}{:02x}", r?, g?, b?))
}

/// A colour worked out as xcolor does, RGB from 0 to 1: a mix with white (`blue!15`) is that much
/// of the colour in white. A name xcolor alone doesn't know is grey.
fn rgb(value: &str) -> [f64; 3] {
    if let Some(bytes) = hex(value) {
        return bytes.map(|b| f64::from(b) / 255.);
    }
    let lower = value.to_lowercase();
    let mut parts = lower.split('!');
    let first = parts.next().unwrap_or_default();
    let grey = [0.5; 3];
    // the colour so far, and how much of it there is over white
    let mut colour = xcolor(first).unwrap_or(grey);
    let mut strength = if first == "white" { 0. } else { 1. };
    let rest: Vec<&str> = parts.collect();
    for pair in rest.chunks(2) {
        let share = pair[0].parse::<f64>().unwrap_or(0.).min(100.) / 100.;
        let other = pair.get(1).copied().unwrap_or("white");
        if other == "white" {
            strength *= share;
        } else {
            let second = xcolor(other).unwrap_or(grey);
            for (c, s) in colour.iter_mut().zip(second) {
                *c = share * (*c * strength + 1. - strength) + (1. - share) * s;
            }
            strength = 1.;
        }
    }
    colour.map(|c| c * strength + 1. - strength)
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to 0 to 255 first"
)]
fn byte(c: f64) -> u8 {
    // JavaScript's Math.round, as colourCss
    (c * 255. + 0.5).floor().clamp(0., 255.) as u8
}

/// A colour for the canvas, as it prints: black or none is the drawing's ink, so it follows the
/// dark canvas; anything else its own RGB.
pub fn paint(value: &str) -> Paint {
    if value.is_empty() || value.eq_ignore_ascii_case("black") {
        return Paint::Ink;
    }
    let [r, g, b] = rgb(value).map(byte);
    Paint::Rgb(r, g, b)
}

/// `share` (0 to 1) of a colour over white: a light fill or a pattern shown as a tint.
pub fn tint(value: &str, share: f64) -> Paint {
    let base = if value.is_empty() {
        [0.; 3]
    } else {
        rgb(value)
    };
    let [r, g, b] = base.map(|c| byte(c * share + 1. - share));
    Paint::Rgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_written_as_2_8_wrote_them() {
        assert_eq!(tikz_colour("#b0392c"), "{rgb,255:red,176;green,57;blue,44}");
        assert_eq!(tikz_colour("green!50!black"), "green!50!black");
        assert_eq!(
            from_tikz("{rgb,255:red,176;green,57;blue,44}").as_deref(),
            Some("#b0392c")
        );
        assert_eq!(from_tikz("blue!15").as_deref(), Some("blue!15"));
    }

    #[test]
    fn only_colours_xcolor_knows_are_taken() {
        assert!(is_colour("#B0392C"));
        assert!(is_colour("blue!15"));
        assert!(is_colour("red!30!yellow"));
        assert!(is_colour("blue!12.5"));
        assert!(!is_colour("RoyalBlue"));
        assert!(!is_colour("thick"));
        assert!(!is_colour("blue!"));
        assert!(!is_colour("blue!1000"));
    }

    #[test]
    fn mixes_are_worked_out_as_xcolor_does() {
        assert_eq!(paint("black"), Paint::Ink);
        assert_eq!(paint(""), Paint::Ink);
        assert_eq!(paint("blue!12"), Paint::Rgb(224, 224, 255));
        assert_eq!(paint("red!50!blue"), Paint::Rgb(128, 0, 128));
        assert_eq!(paint("RoyalBlue"), Paint::Rgb(128, 128, 128));
        assert_eq!(paint("#ff0000"), Paint::Rgb(255, 0, 0));
        assert_eq!(tint("blue", 0.15), paint("blue!15"));
    }
}
