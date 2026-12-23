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

/// Typst's own colours by name.
const NAMED: [(&str, &str); 18] = [
    ("black", "#000000"),
    ("gray", "#aaaaaa"),
    ("silver", "#dddddd"),
    ("white", "#ffffff"),
    ("navy", "#001f3f"),
    ("blue", "#0074d9"),
    ("aqua", "#7fdbff"),
    ("teal", "#39cccc"),
    ("eastern", "#239dad"),
    ("purple", "#b10dc9"),
    ("fuchsia", "#f012be"),
    ("maroon", "#85144b"),
    ("red", "#ff4136"),
    ("orange", "#ff851b"),
    ("yellow", "#ffdc00"),
    ("olive", "#3d9970"),
    ("green", "#2ecc40"),
    ("lime", "#01ff70"),
];

/// A colour's name as the `rgb(…)` the writer has.
fn worked_out(value: &str) -> Option<String> {
    let (_, hex) = NAMED.iter().find(|(name, _)| *name == value.trim())?;
    Some(format!("rgb(\"{hex}\")"))
}

/// A stroke as the writer has it: `red`, `1pt`, `1pt + red`, or the pairs with a colour's name.
fn settled_stroke(value: &str) -> Option<String> {
    if let Some(inner) = value.strip_prefix('(').and_then(|v| v.strip_suffix(')')) {
        let mut changed = false;
        let parts: Vec<String> = split_top_level(inner)
            .into_iter()
            .map(|part| {
                let paint = part.strip_prefix("paint:").and_then(worked_out);
                changed |= paint.is_some();
                paint.map_or_else(|| part.to_owned(), |paint| format!("paint: {paint}"))
            })
            .collect();
        return changed.then(|| format!("({})", parts.join(", ")));
    }
    let (mut paint, mut thickness) = (None, None);
    for part in value.split('+').map(str::trim) {
        let slot = if part
            .strip_suffix("pt")
            .is_some_and(|n| n.trim().parse::<f64>().is_ok())
        {
            thickness.replace(format!("thickness: {part}"))
        } else if part.starts_with("rgb(\"") {
            paint.replace(format!("paint: {part}"))
        } else {
            paint.replace(format!("paint: {}", worked_out(part)?))
        };
        if slot.is_some() {
            return None;
        }
    }
    let parts: Vec<String> = paint.into_iter().chain(thickness).collect();
    Some(format!("({})", parts.join(", ")))
}

/// A box's or an arrow's line with its fill and stroke as the writer has them, colours by name
/// (`fill: yellow`) worked out; any other line as it is.
pub(super) fn settled(line: &str) -> String {
    let node = line.starts_with("node(");
    let head = if node { "node(" } else { "edge(" };
    let Some(inner) = line.strip_prefix(head).and_then(|l| l.strip_suffix("),")) else {
        return line.to_owned();
    };
    let typed = split_top_level(inner);
    // a takeoff's dot is black until it has a colour
    let dot = typed.iter().any(|a| a.replace(' ', "") == "radius:0.6mm");
    let mut args: Vec<String> = Vec::new();
    let (mut stroke, mut fill) = (None, None);
    for arg in typed {
        if let Some(value) = arg.strip_prefix("stroke:").map(str::trim)
            && value != "none"
            && stroke.is_none()
        {
            let value = settled_stroke(value).unwrap_or_else(|| value.to_owned());
            stroke = Some(format!("stroke: {value}"));
        } else if let Some(value) = arg.strip_prefix("fill:").map(str::trim)
            && value != "none"
            && fill.is_none()
        {
            let paint = worked_out(value).filter(|_| !(dot && value == "black"));
            let value = paint.unwrap_or_else(|| value.to_owned());
            fill = Some(format!("fill: {value}"));
        } else if let Some((name, text)) = arg
            .strip_prefix("text(fill:")
            .and_then(|rest| rest.split_once(")["))
            && let Some(colour) = worked_out(name)
        {
            args.push(format!("text(fill: {colour})[{text}"));
        } else if !arg.is_empty() {
            args.push(arg.to_owned());
        }
    }
    let at = args
        .iter()
        .position(|arg| node && arg.starts_with("name:"))
        .unwrap_or(args.len());
    args.splice(at..at, stroke.into_iter().chain(fill));
    format!("{head}{}),", args.join(", "))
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
