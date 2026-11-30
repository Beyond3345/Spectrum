//! The small pieces a box's or an arrow's line is made of: its comma-separated arguments, its
//! options, its lengths and points, and a stroke's colour, thickness and dash.

// ─── commas and colons outside brackets ───

/// Splits at the commas that aren't inside brackets or braces, nor escaped.
pub(super) fn split_top_level(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut start, mut escaped) = (0i32, 0usize, false);
    for (i, c) in text.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' => escaped = true,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                out.push(text[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(text[start..].trim());
    out
}

/// The options of a node or an edge, as `key: value` pairs.
pub(super) fn options_of<'a>(args: &[&'a str]) -> Vec<(&'a str, &'a str)> {
    let mut out = Vec::new();
    for arg in args {
        let mut depth = 0i32;
        let mut at = None;
        for (i, c) in arg.char_indices() {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                ':' if depth == 0 => {
                    at = Some(i);
                    break;
                }
                _ => {}
            }
        }
        if let Some(at) = at {
            out.push((arg[..at].trim(), arg[at + 1..].trim()));
        }
    }
    out
}

pub(super) fn option<'a>(options: &[(&'a str, &'a str)], key: &str) -> Option<&'a str> {
    options
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, value)| *value)
}

// ─── the pieces a line is made of ───

/// A length as a canvas centimetre value: `2cm` or `0.6mm`.
pub(super) fn length(value: &str) -> Option<f64> {
    if let Some(cm) = value.strip_suffix("cm") {
        return cm.trim().parse().ok();
    }
    value
        .strip_suffix("mm")?
        .trim()
        .parse::<f64>()
        .ok()
        .map(|mm| mm / 10.)
}

/// A point in centimetres, as fletcher writes it: `(1cm, -0.5cm)`.
pub(super) fn point(value: &str) -> Option<(f64, f64)> {
    let inner = value.trim().strip_prefix('(')?.strip_suffix(')')?;
    let parts = split_top_level(inner);
    if parts.len() != 2 {
        return None;
    }
    Some((length(parts[0])?, length(parts[1])?))
}

/// `rgb("#rrggbb")` as its colour, `black` or `none` as none.
pub(super) fn colour(value: &str) -> Option<String> {
    let inner = value.trim().strip_prefix("rgb(\"")?.strip_suffix("\")")?;
    (inner.len() == 7 && inner.starts_with('#')).then(|| inner.to_owned())
}

/// A stroke's colour, thickness and dash, as the inspector sets them.
pub(super) fn stroke_style(value: &str) -> Option<(Option<String>, Option<f64>, Option<String>)> {
    let value = value.trim();
    if value == "none" {
        return Some((None, None, None));
    }
    if value.starts_with("rgb(\"") {
        return colour(value).map(|colour| (Some(colour), None, None));
    }
    let inner = value.strip_prefix('(')?.strip_suffix(')')?;
    let mut colour_value = None;
    let mut width = None;
    let mut dash = None;
    for part in split_top_level(inner) {
        if let Some(paint) = part.strip_prefix("paint:") {
            colour_value = Some(colour(paint)?);
        } else if let Some(thickness) = part.strip_prefix("thickness:") {
            width = thickness.trim().strip_suffix("pt")?.trim().parse().ok();
        } else if let Some(name) = part.strip_prefix("dash:") {
            dash = name
                .trim()
                .strip_prefix('"')?
                .strip_suffix('"')
                .map(str::to_owned);
        }
    }
    Some((colour_value, width, dash))
}
