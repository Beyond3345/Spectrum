//! The inspector for what's selected in a circuit (2.8's `panels.tsx`): a part's label, value and
//! marks, its poles, turns and options; a wire's routes, arrows and marks; an annotation's look.
//! Every name and letter is a text field, a value is a siunitx field (N19), and a part only shows
//! the flips that change it (N22).

use super::code::clean_name;
use super::geometry::{Locator, ShapeOf, path_frame, wire_path};
use super::labels::{plus_at_start, side_name};
use super::model::{CataloguePart, CircuitModel, Element, Mark, NodePart, PathPart, Wire, part};
use super::style::CircuitStyle;
use crate::draw::annotate;
use crate::draw::colour::is_colour;
use crate::draw::{P, sets};
use crate::studio::{Field, FieldKind, FieldValue, Inspector};
use serde_json::Value;

/// The fold a part's quieter rows sit in.
const MORE: &str = "Voltage, current and more";
const WIRE_MARKS: &str = "Current and flow";
const PINS: &str = "IC package pin numbers";

fn row(
    id: impl Into<String>,
    label: impl Into<String>,
    kind: FieldKind,
    value: FieldValue,
) -> Field {
    Field {
        id: id.into(),
        label: label.into(),
        kind,
        value,
        fold: None,
    }
}

fn text(id: impl Into<String>, label: impl Into<String>, value: Option<&str>) -> Field {
    row(
        id,
        label,
        FieldKind::Text,
        FieldValue::Text(value.unwrap_or_default().to_owned()),
    )
}

fn toggle(id: impl Into<String>, label: impl Into<String>, on: bool) -> Field {
    row(id, label, FieldKind::Toggle, FieldValue::On(on))
}

fn choice(
    id: impl Into<String>,
    label: impl Into<String>,
    options: &[(&str, &str)],
    value: Option<&str>,
) -> Field {
    let options = options
        .iter()
        .map(|(v, l)| ((*v).to_owned(), (*l).to_owned()))
        .collect();
    row(
        id,
        label,
        FieldKind::Choice(options),
        FieldValue::Text(value.unwrap_or_default().to_owned()),
    )
}

fn folded(mut field: Field, fold: &'static str) -> Field {
    field.fold = Some(fold);
    field
}

const DIRS: [(&str, &str); 3] = [
    ("", "Default direction"),
    (">", "Forwards"),
    ("<", "Backwards"),
];
const POLES: [(&str, &str); 3] = [("", "None"), ("*", "Filled dot"), ("o", "Open dot")];
const ROUTES: [(&str, &str); 3] = [
    ("--", "Straight"),
    ("-|", "Across, then up/down"),
    ("|-", "Up/down, then across"),
];
const ARROWS: [(&str, &str); 4] = [
    ("", "None"),
    ("->", "At the end"),
    ("<-", "At the start"),
    ("<->", "At both ends"),
];
const FONTS: [(&str, &str); 5] = [
    ("scriptsize", "Script"),
    ("footnotesize", "Footnote"),
    ("small", "Small"),
    ("", "Normal"),
    ("large", "Large"),
];
const PIN_SHOWS: [(&str, &str); 3] = [("", "Letters"), ("numbers", "Pin #"), ("both", "Both")];
const LIQUIDS: [(&str, &str); 4] = [
    ("", "None"),
    ("water", "Water"),
    ("oil", "Oil"),
    ("mercury", "Mercury"),
];

/// What a mark's last row sets.
#[derive(Clone, Copy)]
enum MarkKind<'a> {
    /// A voltage's polarity, which way round by the style's voltage direction.
    Voltage(Option<&'a str>),
    /// A current's or flow's direction.
    Arrow,
}

/// A mark's rows: its text, its side (named as the part runs now) and its direction; a voltage's
/// direction is Flip polarity.
fn mark_rows(
    id: &str,
    label: &str,
    mark: Option<&Mark>,
    u: P,
    kind: MarkKind,
    fold: &'static str,
) -> Vec<Field> {
    let (above, below) = (side_name(u, 1), side_name(u, -1));
    let side = mark.and_then(|m| m.side.as_deref());
    let dir = mark.and_then(|m| m.dir.as_deref());
    let mut rows = vec![
        text(id, label, mark.map(|m| m.text.as_str())),
        choice(
            format!("{id}Side"),
            format!("{label} side"),
            &[("", "Default side"), ("^", above), ("_", below)],
            side,
        ),
    ];
    rows.push(match kind {
        MarkKind::Voltage(voltage_dir) => toggle(
            format!("{id}Flip"),
            "Flip polarity",
            !plus_at_start(voltage_dir, dir),
        ),
        MarkKind::Arrow => choice(format!("{id}Dir"), format!("{label} direction"), &DIRS, dir),
    });
    rows.into_iter().map(|r| folded(r, fold)).collect()
}

/// A part's options: a choice for each group that exclude each other, a switch for each of the
/// rest; a manometer's liquids and levels.
fn option_rows(part: &CataloguePart, options: &[String]) -> Vec<Field> {
    if let Some((liquids, levels)) = sets::fluid_levels(&part.tikz) {
        let value_of = |key: &str| {
            options
                .iter()
                .find_map(|o| o.strip_prefix(key)?.strip_prefix('='))
        };
        let mut rows: Vec<Field> = liquids
            .iter()
            .enumerate()
            .map(|(i, label)| {
                let key = liquid_key(i);
                choice(format!("liquid:{key}"), *label, &LIQUIDS, value_of(&key))
            })
            .collect();
        rows.extend(levels.iter().map(|level| {
            let key = format!("{}/{}", part.tikz, level.key);
            let value = value_of(&key)
                .and_then(|v| v.parse().ok())
                .unwrap_or(level.start);
            row(
                format!("level:{key}"),
                format!("{} (cm)", level.label),
                FieldKind::Number,
                FieldValue::Number(value),
            )
        }));
        return rows;
    }
    let mut rows: Vec<Field> = part
        .enum_options
        .iter()
        .map(|group| {
            let current = options
                .iter()
                .find(|o| group.values.iter().any(|v| &v.name == *o));
            let mut choices = vec![("", "Style default")];
            choices.extend(
                group
                    .values
                    .iter()
                    .map(|v| (v.name.as_str(), v.label.as_str())),
            );
            choice(
                format!("choice:{}", group.label),
                group.label.as_str(),
                &choices,
                current.map(String::as_str),
            )
        })
        .collect();
    rows.extend(part.options.iter().map(|option| {
        toggle(
            format!("option:{}", option.name),
            option.label.as_str(),
            options.contains(&option.name),
        )
    }));
    rows
}

fn liquid_key(i: usize) -> String {
    if i == 0 {
        "spx/fluid/liquid".to_owned()
    } else {
        format!("spx/fluid/liquid {}", i + 1)
    }
}

fn path_rows(el: &PathPart, part: &CataloguePart, u: P, style: &CircuitStyle) -> Vec<Field> {
    let mut rows = Vec::new();
    if part.text {
        rows.push(text("text", "Text", el.text.as_deref()));
    }
    rows.push(text(
        "label",
        "Label",
        el.label.as_ref().map(|l| l.text.as_str()),
    ));
    rows.push(choice(
        "labelSide",
        "Label side",
        &[("", side_name(u, 1)), ("_", side_name(u, -1))],
        el.label
            .as_ref()
            .and_then(|l| l.side.as_deref())
            .filter(|s| *s == "_"),
    ));
    rows.push(row(
        "value",
        "Value",
        FieldKind::Value,
        FieldValue::Text(el.value.clone().unwrap_or_default()),
    ));
    let voltage = MarkKind::Voltage(style.voltage_dir);
    rows.extend(mark_rows(
        "voltage",
        "Voltage",
        el.voltage.as_ref(),
        u,
        voltage,
        MORE,
    ));
    rows.extend(mark_rows(
        "current",
        "Current",
        el.current.as_ref(),
        u,
        MarkKind::Arrow,
        MORE,
    ));
    rows.extend(mark_rows(
        "flow",
        "Flow",
        el.flow.as_ref(),
        u,
        MarkKind::Arrow,
        MORE,
    ));
    let (from, to) = el.poles.clone().unwrap_or_default();
    rows.push(folded(
        choice("poleStart", "Pole at the start", &POLES, Some(&from)),
        MORE,
    ));
    rows.push(folded(
        choice("poleEnd", "Pole at the end", &POLES, Some(&to)),
        MORE,
    ));
    // only the flips that change how this part looks (N22)
    if part.mirrors() {
        let mirror = toggle("mirror", "Mirror (flip across the wire)", el.mirror);
        rows.push(folded(mirror, MORE));
    }
    if part.inverts() {
        let invert = toggle("invert", "Invert (turn end for end)", el.invert);
        rows.push(folded(invert, MORE));
    }
    rows.push(folded(
        row(
            "size",
            "Size (%)",
            FieldKind::Number,
            FieldValue::Number((el.size.unwrap_or(1.) * 100.).round()),
        ),
        MORE,
    ));
    rows.push(folded(text("name", "Name", el.name.as_deref()), MORE));
    rows.extend(option_rows(part, &el.options));
    rows
}

fn node_rows(el: &NodePart, part: &CataloguePart) -> Vec<Field> {
    let mut rows = Vec::new();
    if part.text {
        rows.push(text("text", "Text", el.text.as_deref()));
    }
    if !part.draws_symbol() {
        rows.push(annotate::colour_field(
            "colour",
            "Colour",
            "Black",
            el.colour.as_ref(),
        ));
        rows.push(toggle("bold", "Bold", el.bold));
        rows.push(toggle("italic", "Italic", el.italic));
        rows.push(choice("font", "Size", &FONTS, el.font.as_deref()));
    }
    rows.push(text("name", "Name", el.name.as_deref()));
    let turn = el.rotate.unwrap_or(0.).rem_euclid(360.);
    let turns: Vec<(String, String)> = (0..8u16)
        .map(|i| (format!("{}", i * 45), format!("{}°", i * 45)))
        .collect();
    rows.push(row(
        "rotate",
        "Rotation",
        FieldKind::Choice(turns),
        FieldValue::Text(crate::format::js_number(turn)),
    ));
    rows.push(toggle("flipX", "Flip left to right", el.flip_x));
    rows.push(toggle("flipY", "Flip top to bottom", el.flip_y));
    if !part.pins.is_empty() && part.draws_symbol() && part.set.is_none() {
        let letters: Vec<&str> = part
            .pin_labels()
            .map(|(pin, _)| if pin == "bulk" { "B" } else { pin })
            .collect();
        let label = if letters.is_empty() {
            "Label pins".to_owned()
        } else {
            format!("Label pins ({})", letters.join(", "))
        };
        rows.push(toggle("pinLabels", label, el.pin_labels));
        // the package's pin numbers, in place of the letters or beside them (N22)
        rows.push(folded(
            choice("pinShow", "Show", &PIN_SHOWS, el.pin_show.as_deref()),
            PINS,
        ));
        rows.extend(part.pins.iter().map(|pin| {
            let number = el.pin_numbers.get(pin).and_then(Value::as_str);
            folded(
                text(format!("pin:{pin}"), format!("Pin # of {pin}"), number),
                PINS,
            )
        }));
    }
    rows.extend(option_rows(part, &el.options));
    rows
}

fn wire_rows(el: &Wire, legs: &[P]) -> Vec<Field> {
    let mut rows = Vec::new();
    for i in 0..el.routes.len() {
        let label = if el.routes.len() > 1 {
            format!("Segment {}", i + 1)
        } else {
            "Route".to_owned()
        };
        rows.push(choice(
            format!("route:{i}"),
            label,
            &ROUTES,
            Some(el.route(i)),
        ));
        let u = legs.get(i).copied().unwrap_or(P::new(1., 0.));
        let n = if el.routes.len() > 1 {
            format!(" {}", i + 1)
        } else {
            String::new()
        };
        let current = mark_rows(
            &format!("current:{i}:"),
            &format!("Current{n}"),
            el.current(i),
            u,
            MarkKind::Arrow,
            WIRE_MARKS,
        );
        let flow = mark_rows(
            &format!("flow:{i}:"),
            &format!("Flow{n}"),
            el.flow(i),
            u,
            MarkKind::Arrow,
            WIRE_MARKS,
        );
        rows.extend(current.into_iter().chain(flow));
    }
    rows.push(choice(
        "arrows",
        "Arrowheads",
        &ARROWS,
        el.arrows.as_deref(),
    ));
    rows
}

/// The rows every picked annotation shares, and picked Text's colour: one change goes to all.
fn shared_rows(picked: &[&Element]) -> Vec<Field> {
    let mut rows: Vec<Field> = Vec::new();
    let annotations: Vec<&annotate::Annotation> = picked
        .iter()
        .filter_map(|el| match el {
            Element::Annotation(a) => Some(a),
            _ => None,
        })
        .collect();
    let texts = picked.iter().any(|el| super::edit::is_text(el));
    for a in &annotations {
        for field in annotate::fields(a) {
            if matches!(field.id.as_str(), "colour" | "dash" | "width")
                && !rows.iter().any(|r| r.id == field.id)
            {
                rows.push(field);
            }
        }
    }
    if rows.is_empty() && texts {
        rows.push(annotate::colour_field("colour", "Colour", "Black", None));
    }
    rows
}

/// What the inspector shows for the selection.
pub fn inspector(
    model: &CircuitModel,
    style: &CircuitStyle,
    shape_of: ShapeOf,
    selection: &[String],
) -> Option<Inspector> {
    let picked: Vec<&Element> = selection.iter().filter_map(|id| model.find(id)).collect();
    let [el] = picked[..] else {
        return (!picked.is_empty()).then(|| Inspector {
            title: format!("{} items", picked.len()),
            fields: shared_rows(&picked),
        });
    };
    let locator = Locator::new(model, shape_of);
    Some(match el {
        Element::Annotation(a) => Inspector {
            title: annotate::title(a).to_owned(),
            fields: annotate::fields(a),
        },
        Element::Wire(wire) => {
            // which way each segment's first leg runs, so a mark's sides are named as they look
            let ends: Vec<P> = wire.points.iter().map(|p| locator.pos(p)).collect();
            let legs: Vec<P> = ends
                .windows(2)
                .enumerate()
                .map(|(i, pair)| {
                    let leg = wire_path(pair, &[wire.route(i)]);
                    path_frame(leg[0], leg.get(1).copied().unwrap_or(pair[1])).u
                })
                .collect();
            Inspector {
                title: "Wire".into(),
                fields: wire_rows(wire, &legs),
            }
        }
        Element::Path(path) => {
            let part = part(&path.kind)?;
            let u = path_frame(locator.pos(&path.a), locator.pos(&path.b)).u;
            Inspector {
                title: part.label.clone(),
                fields: path_rows(path, part, u, style),
            }
        }
        Element::Node(node) => {
            let part = part(&node.kind)?;
            Inspector {
                title: part.label.clone(),
                fields: node_rows(node, part),
            }
        }
        Element::SubCircuit(sub) => Inspector {
            title: model
                .subcircuit(&sub.kind)
                .map_or_else(|| "Sub-circuit".to_owned(), |def| def.title().to_owned()),
            fields: vec![Field {
                id: "name".into(),
                label: "Name".into(),
                kind: FieldKind::Text,
                value: FieldValue::Text(sub.name.clone().unwrap_or_default()),
                fold: None,
            }],
        },
    })
}

fn some(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.to_owned())
}

/// A mark with a row of it set: `suffix` is `""` (its text), `Side`, `Dir` or `Flip`. No mark is
/// left when it says nothing.
fn set_mark(
    mark: &mut Option<Mark>,
    suffix: &str,
    value: &FieldValue,
    voltage_dir: Option<&str>,
) -> bool {
    let mut m = mark.clone().unwrap_or_default();
    match (suffix, value) {
        ("", FieldValue::Text(t)) => m.text.clone_from(t),
        ("Side", FieldValue::Text(t)) if matches!(t.as_str(), "" | "^" | "_") => m.side = some(t),
        ("Dir", FieldValue::Text(t)) if matches!(t.as_str(), "" | ">" | "<") => m.dir = some(t),
        ("Flip", FieldValue::On(on)) => {
            m.dir = on.then(|| if voltage_dir == Some("RP") { ">" } else { "<" }.to_owned());
        }
        _ => return false,
    }
    *mark = (!m.text.is_empty() || m.side.is_some() || m.dir.is_some()).then_some(m);
    true
}

/// A part's options with one of [`option_rows`]' rows set.
fn set_option(
    part: &CataloguePart,
    options: &mut Vec<String>,
    field: &str,
    value: &FieldValue,
) -> bool {
    if let (Some(name), FieldValue::On(on)) = (field.strip_prefix("option:"), value) {
        if !part.options.iter().any(|o| o.name == name) {
            return false;
        }
        options.retain(|o| o != name);
        if *on {
            options.push(name.to_owned());
        }
        return true;
    }
    if let (Some(label), FieldValue::Text(picked)) = (field.strip_prefix("choice:"), value) {
        let Some(group) = part.enum_options.iter().find(|g| g.label == label) else {
            return false;
        };
        let known = |name: &str| group.values.iter().any(|v| v.name == name);
        if !picked.is_empty() && !known(picked) {
            return false;
        }
        options.retain(|o| !known(o));
        options.extend(some(picked));
        return true;
    }
    let Some((_, levels)) = sets::fluid_levels(&part.tikz) else {
        return false;
    };
    let mut set = |key: &str, value: Option<String>| {
        options.retain(|o| {
            o.strip_prefix(key)
                .is_none_or(|rest| !rest.starts_with('='))
        });
        options.extend(value.map(|v| format!("{key}={v}")));
    };
    match (field.split_once(':'), value) {
        (Some(("liquid", key)), FieldValue::Text(liquid))
            if LIQUIDS.iter().any(|(l, _)| l == liquid) =>
        {
            set(key, some(liquid));
            true
        }
        (Some(("level", key)), FieldValue::Number(n)) if n.is_finite() => {
            let Some(level) = levels
                .iter()
                .find(|l| key == format!("{}/{}", part.tikz, l.key))
            else {
                return false;
            };
            let v = (n.clamp(level.lowest, level.highest) * 1000.).round() / 1000.;
            // one at its starting value is left out, so a part with none set writes the plain pic
            #[allow(clippy::float_cmp, reason = "2.8 drops exactly the start")]
            set(key, (v != level.start).then(|| crate::format::js_number(v)));
            true
        }
        _ => false,
    }
}

fn set_path(
    el: &mut PathPart,
    part: &CataloguePart,
    style: &CircuitStyle,
    field: &str,
    value: &FieldValue,
) -> bool {
    for (id, mark) in [
        ("voltage", &mut el.voltage),
        ("current", &mut el.current),
        ("flow", &mut el.flow),
    ] {
        if let Some(suffix) = field.strip_prefix(id) {
            return set_mark(mark, suffix, value, style.voltage_dir);
        }
    }
    match (field, value) {
        ("text", FieldValue::Text(t)) if part.text => el.text = some(t),
        ("label", FieldValue::Text(t)) => {
            let side = el.label.as_ref().and_then(|l| l.side.clone());
            el.label = (!t.is_empty() || side.is_some()).then(|| Mark {
                text: t.clone(),
                side,
                dir: None,
            });
        }
        ("labelSide", FieldValue::Text(side)) if matches!(side.as_str(), "" | "_") => {
            let text = el
                .label
                .as_ref()
                .map(|l| l.text.clone())
                .unwrap_or_default();
            el.label = (!text.is_empty() || !side.is_empty()).then(|| Mark {
                text,
                side: some(side),
                dir: None,
            });
        }
        ("value", FieldValue::Text(t)) => el.value = some(t),
        ("poleStart" | "poleEnd", FieldValue::Text(pole))
            if matches!(pole.as_str(), "" | "*" | "o") =>
        {
            let (mut from, mut to) = el.poles.clone().unwrap_or_default();
            if field == "poleStart" {
                from.clone_from(pole);
            } else {
                to.clone_from(pole);
            }
            el.poles = (!from.is_empty() || !to.is_empty()).then_some((from, to));
        }
        ("mirror", FieldValue::On(on)) => el.mirror = *on,
        ("invert", FieldValue::On(on)) => el.invert = *on,
        ("size", FieldValue::Number(percent)) if percent.is_finite() => {
            // in steps of 5 %, from half to twice the style's size
            let size = ((percent / 5.).round() * 5.).clamp(50., 200.) / 100.;
            el.size = ((size - 1.).abs() > 1e-9).then_some(size);
        }
        ("name", FieldValue::Text(t)) => el.name = some(&clean_name(t)),
        _ => return set_option(part, &mut el.options, field, value),
    }
    true
}

fn set_node(el: &mut NodePart, part: &CataloguePart, field: &str, value: &FieldValue) -> bool {
    match (field, value) {
        ("text", FieldValue::Text(t)) if part.text => el.text = some(t),
        ("colour", FieldValue::Text(t)) if !part.draws_symbol() => {
            let typed = t.trim();
            if !typed.is_empty() && !is_colour(typed) {
                return false;
            }
            el.colour = some(typed);
        }
        ("bold", FieldValue::On(on)) => el.bold = *on,
        ("italic", FieldValue::On(on)) => el.italic = *on,
        ("font", FieldValue::Text(font)) if FONTS.iter().any(|(f, _)| f == font) => {
            el.font = some(font);
        }
        ("name", FieldValue::Text(t)) => el.name = some(&clean_name(t)),
        ("rotate", FieldValue::Text(t)) => {
            let Ok(turn) = t.parse::<f64>() else {
                return false;
            };
            el.rotate = Some(turn.rem_euclid(360.));
        }
        ("flipX", FieldValue::On(on)) => el.flip_x = *on,
        ("flipY", FieldValue::On(on)) => el.flip_y = *on,
        ("pinLabels", FieldValue::On(on)) => el.pin_labels = *on,
        ("pinShow", FieldValue::Text(show)) if PIN_SHOWS.iter().any(|(s, _)| s == show) => {
            el.pin_show = some(show);
            // choosing what to show shows it
            el.pin_labels = el.pin_labels || !show.is_empty();
        }
        (_, FieldValue::Text(number)) if field.starts_with("pin:") => {
            let pin = &field[4..];
            if !part.pins.iter().any(|p| p == pin) {
                return false;
            }
            match some(number.trim()) {
                Some(number) => el.pin_numbers.insert(pin.to_owned(), number.into()),
                None => el.pin_numbers.remove(pin),
            };
        }
        _ => return set_option(part, &mut el.options, field, value),
    }
    true
}

fn set_wire(el: &mut Wire, field: &str, value: &FieldValue) -> bool {
    if let ("arrows", FieldValue::Text(arrows)) = (field, value) {
        if !ARROWS.iter().any(|(a, _)| a == arrows) {
            return false;
        }
        el.arrows = some(arrows);
        return true;
    }
    let mut parts = field.splitn(3, ':');
    let (Some(kind), Some(Ok(i))) = (parts.next(), parts.next().map(str::parse::<usize>)) else {
        return false;
    };
    if i >= el.routes.len() {
        return false;
    }
    match (kind, value) {
        ("route", FieldValue::Text(route)) if ROUTES.iter().any(|(r, _)| r == route) => {
            el.routes[i].clone_from(route);
            true
        }
        ("current" | "flow", _) => {
            // one place per segment, the list dropped when it has none
            let marks = if kind == "current" {
                &mut el.currents
            } else {
                &mut el.flows
            };
            let mut list = marks.clone().unwrap_or_default();
            list.resize(el.routes.len(), None);
            if !set_mark(&mut list[i], parts.next().unwrap_or_default(), value, None) {
                return false;
            }
            *marks = list.iter().any(Option::is_some).then_some(list);
            true
        }
        _ => false,
    }
}

/// Sets a row of the inspector. `false`: the row isn't one the selection has, or the value isn't
/// one it takes.
pub fn set_field(
    model: &mut CircuitModel,
    style: &CircuitStyle,
    selection: &[String],
    field: &str,
    value: &FieldValue,
) -> bool {
    let picked: Vec<String> = selection
        .iter()
        .filter(|id| model.find(id).is_some())
        .cloned()
        .collect();
    if let [id] = &picked[..] {
        return match model.find_mut(id) {
            Some(Element::Annotation(a)) => annotate::set_field(a, field, value),
            Some(Element::Wire(wire)) => set_wire(wire, field, value),
            Some(Element::Path(path)) => {
                part(&path.kind).is_some_and(|p| set_path(path, p, style, field, value))
            }
            Some(Element::Node(node)) => {
                part(&node.kind).is_some_and(|p| set_node(node, p, field, value))
            }
            Some(Element::SubCircuit(sub)) => match (field, value) {
                ("name", FieldValue::Text(name)) => {
                    sub.name = (!name.trim().is_empty()).then(|| name.clone());
                    true
                }
                _ => false,
            },
            None => false,
        };
    }
    // one change to every picked annotation, and the colour to picked Text too
    let mut changed = false;
    for id in &picked {
        let text = model.find(id).is_some_and(super::edit::is_text);
        match model.find_mut(id) {
            Some(Element::Annotation(a)) => changed |= annotate::set_field(a, field, value),
            Some(Element::Node(node)) if text && field == "colour" => {
                changed |= part(&node.kind).is_some_and(|p| set_node(node, p, field, value));
            }
            _ => {}
        }
    }
    changed
}
