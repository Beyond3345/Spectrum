//! Where a circuit's texts go (2.8's `labels.ts`): a path part's label, value, voltage, current
//! and flow as circuitikz puts them, so none overlaps another; labels beside a part clear of its
//! symbol's drawn outline; and the letters Label pins writes beside a transistor's pins.

use super::geometry::{PathFrame, Turn, place_node_offset};
use super::model::{Mark, NodePart, PathPart, PinSide, part};
use super::style::CircuitStyle;
use crate::draw::{Outline, P};
use crate::studios::kit::label_tex;

/// Grid steps between a label and the outline.
const GAP: f64 = 0.3;

/// A text's width and height, in grid steps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextSize {
    pub w: f64,
    pub h: f64,
}

/// Where a path part's label goes (its centre): on `side` (1 the left of a→b, circuitikz's `^`;
/// -1 its `_`), clear of the symbol's outline (from the middle, x along the part) as mirror and
/// size draw it.
pub fn path_label_at(
    part: &PathPart,
    frame: &PathFrame,
    outline: &Outline,
    side: i8,
    text: TextSize,
) -> P {
    let s = part.size.filter(|s| *s != 0.).unwrap_or(1.);
    let (low, high) = if part.mirror {
        (-outline.max_y * s, -outline.min_y * s)
    } else {
        (outline.min_y * s, outline.max_y * s)
    };
    let side = f64::from(side);
    // how far the outline reaches that way, then half the label's extent that way
    let reach = if side > 0. { high } else { -low }.max(0.);
    let d = P::new(-frame.u.y * side, frame.u.x * side);
    let t = reach + d.x.abs() * text.w / 2. + d.y.abs() * text.h / 2. + GAP;
    P::new(frame.mid.x + d.x * t, frame.mid.y + d.y * t)
}

/// Where a node part's name goes (its centre): above the outline as the part is turned and
/// flipped, and above `tops` (from the part's point), its pin letters' tops.
pub fn node_name_at(part: &NodePart, outline: &Outline, size: TextSize, tops: &[f64]) -> P {
    let corners = [
        P::new(outline.min_x, outline.min_y),
        P::new(outline.max_x, outline.min_y),
        P::new(outline.max_x, outline.max_y),
        P::new(outline.min_x, outline.max_y),
    ]
    .map(|p| place_node_offset(part.into(), p));
    let min_x = corners.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
    let max_x = corners
        .iter()
        .map(|p| p.x)
        .fold(f64::NEG_INFINITY, f64::max);
    let top = corners
        .iter()
        .map(|p| p.y)
        .chain(tops.iter().copied())
        .fold(f64::NEG_INFINITY, f64::max);
    P::new(
        part.at.x + f64::midpoint(min_x, max_x),
        part.at.y + top + size.h / 2. + GAP,
    )
}

/// Which way a path part's side lies as it runs (`u`, from a to b): 1 is circuitikz's `^`, the
/// left of a→b.
pub fn side_name(u: P, side: i8) -> &'static str {
    let side = f64::from(side);
    let n = P::new(-u.y * side, u.x * side);
    if n.y.abs() >= n.x.abs() - 1e-9 {
        if n.y > 0. { "Above" } else { "Below" }
    } else if n.x < 0. {
        "Left"
    } else {
        "Right"
    }
}

/// Whether a voltage's + is at the part's start (a), with circuitikz's american voltages: `v` and
/// `v>` put it there, and `v<` at the end, but `voltage dir=RP` turns `v>` and `v<` round.
pub fn plus_at_start(voltage_dir: Option<&str>, dir: Option<&str>) -> bool {
    if voltage_dir == Some("RP") {
        dir != Some(">")
    } else {
        dir != Some("<")
    }
}

/// One of Label pins' letters: the pin, its letter, and which way it sits from the pin (x and y
/// each -1, 0 or 1).
#[derive(Clone, Debug, PartialEq)]
pub struct PinSpot {
    pub pin: String,
    pub letter: String,
    pub dir: P,
}

/// Label pins: the letter goes beyond the pin's end, along its lead, and to the gate's side of a
/// drain or source lead (above a gate's or bulk's), so it stays clear of the body and beside the
/// wire that joins there; turned and flipped with the part.
pub fn pin_label_spots(kind: &str, turn: Turn) -> Vec<PinSpot> {
    let Some(part) = part(kind) else {
        return Vec::new();
    };
    part.pin_labels()
        .map(|(pin, side)| PinSpot {
            pin: pin.to_owned(),
            letter: if pin == "bulk" { "B" } else { pin }.to_owned(),
            dir: spot_dir(side, turn),
        })
        .collect()
}

/// What Label pins writes beside a placed part's pins (N22): the catalogue's letters as 2.8 wrote
/// them, the package's pin numbers in their place (`pinShow: "numbers"`), or each beside the other
/// (`"both"`). A pin with no letter in the catalogue (an op amp's, a chip's) takes its number the
/// same way, on the side its lead leaves the symbol. Nothing unless the part's pins are labelled.
pub fn pin_texts(el: &NodePart) -> Vec<PinSpot> {
    let Some(part) = part(&el.kind).filter(|_| el.pin_labels) else {
        return Vec::new();
    };
    let lettered = pin_label_spots(&el.kind, el.into());
    let show = el.pin_show.as_deref().unwrap_or("letters");
    if show == "letters" {
        return lettered;
    }
    let number = |pin: &str| {
        el.pin_numbers
            .get(pin)
            .and_then(|n| n.as_str())
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(label_tex)
    };
    part.pins
        .iter()
        .filter_map(|pin| {
            let spot = lettered.iter().find(|spot| &spot.pin == pin);
            let letter = spot.map(|s| s.letter.as_str()).filter(|_| show == "both");
            let text = match (letter, number(pin)) {
                (Some(letter), Some(number)) => format!("{letter}\\,{number}"),
                (Some(letter), None) => letter.to_owned(),
                (None, Some(number)) => number,
                (None, None) => return None,
            };
            Some(PinSpot {
                pin: pin.clone(),
                letter: text,
                dir: spot.map_or_else(
                    || spot_dir(lead_side(&part.pins, pin), el.into()),
                    |spot| spot.dir,
                ),
            })
        })
        .collect()
}

/// The way a pin with no side in the catalogue leaves its symbol, by its name: an op amp's `out`
/// to the right, a chip's second half of pins up its right side, the rest to the left.
fn lead_side(pins: &[String], pin: &str) -> PinSide {
    let numbered = pin
        .strip_prefix("pin ")
        .and_then(|n| n.parse::<usize>().ok());
    match pin {
        "up" | "top" | "north" => PinSide::Up,
        "down" | "bottom" | "south" => PinSide::Down,
        "east" | "right" | "B1" | "B2" => PinSide::Right,
        _ if pin.starts_with("out") => PinSide::Right,
        _ if numbered.is_some_and(|n| n > pins.len() / 2) => PinSide::Right,
        _ => PinSide::Left,
    }
}

/// Which way a pin's text sits from the pin: beyond its end, along its lead, and to the gate's
/// side of a lead that runs up or down (above one that runs across); turned with the part.
fn spot_dir(side: PinSide, turn: Turn) -> P {
    let out = match side {
        PinSide::Left => P::new(-1., 0.),
        PinSide::Right => P::new(1., 0.),
        PinSide::Up => P::new(0., 1.),
        PinSide::Down => P::new(0., -1.),
    };
    compass(place_node_offset(
        turn,
        P::new(
            if out.x == 0. { -1. } else { out.x },
            if out.y == 0. { 1. } else { out.y },
        ),
    ))
}

/// Within 22.5° of an axis is along it, as a 45° turn gives: x and y each -1, 0 or 1.
fn compass(d: P) -> P {
    let step = |c: f64| {
        if c.abs() / d.x.hypot(d.y) > 0.39 {
            c.signum()
        } else {
            0.
        }
    };
    P::new(step(d.x), step(d.y))
}

/// circuitikz's voltage sources (`bipole/is voltage`): a voltage with no side goes above them, a
/// current before them, backwards.
const VOLTAGE_SOURCES: [&str; 9] = [
    "V",
    "sV",
    "cV",
    "battery",
    "battery1",
    "pvsource",
    "pvmodule",
    "mutildesource",
    "musinesource",
];
/// The ones whose + and − are drawn inside: their voltage is only its name.
const INNER_SIGNS: [&str; 4] = ["V", "cV", "mutildesource", "musinesource"];

/// Where a current or flow sits on a part's lead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarkAt {
    /// 1 is `^`, -1 is `_`.
    pub side: i8,
    /// Before the symbol, not after it.
    pub start: bool,
    /// Pointing from b to a.
    pub back: bool,
    /// Off the side it was given, to keep clear of the voltage or the current.
    pub moved: bool,
}

/// Where + and − go: inside a source's symbol, beside a source's body, or by the leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignsAt {
    Inside,
    Beside,
    Leads,
}

/// Where a path part's texts go (1 is `^`, -1 is `_`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarkLayout {
    /// The voltage's side; 0 when there is none, or it sits on the line (+ and − between two
    /// points).
    pub voltage: i8,
    pub signs_at: SignsAt,
    pub label: i8,
    pub value: i8,
    /// The label and value together as two lines, label first.
    pub stacked: bool,
    pub current: Option<MarkAt>,
    pub flow: Option<MarkAt>,
}

/// The texts of a path part, or of a wire's segment (kind `short`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Marks<'a> {
    /// The catalogue id.
    pub kind: &'a str,
    pub label: Option<&'a Mark>,
    pub value: Option<&'a str>,
    pub voltage: Option<&'a Mark>,
    pub current: Option<&'a Mark>,
    pub flow: Option<&'a Mark>,
}

impl<'a> From<&'a PathPart> for Marks<'a> {
    fn from(el: &'a PathPart) -> Self {
        Self {
            kind: &el.kind,
            label: el.label.as_ref(),
            value: el.value.as_deref(),
            voltage: el.voltage.as_ref(),
            current: el.current.as_ref(),
            flow: el.flow.as_ref(),
        }
    }
}

fn side_of(mark: Option<&Mark>, fallback: i8) -> i8 {
    match mark.and_then(|m| m.side.as_deref()) {
        Some("^") => 1,
        Some("_") => -1,
        _ => fallback,
    }
}

/// As circuitikz puts them, so none overlaps another. A voltage keeps its side to itself: a
/// label, value, current or flow that would share it goes to the other side, the label and value
/// then together as two lines. The value goes opposite the label. A flow that meets a current at
/// the same end of the part goes to the other end (on a wire, to the other side). Currents and
/// flows sit on a lead, before (start) or after the symbol.
pub fn mark_layout(el: &Marks, style: &CircuitStyle) -> MarkLayout {
    let tikz = part(el.kind).map_or("", |p| p.tikz.as_str());
    let source = VOLTAGE_SOURCES.contains(&tikz);
    let signs = style.signs();
    let rp = style.voltage_dir == Some("RP");
    let dir = |mark: Option<&Mark>| mark.and_then(|m| m.dir.clone());
    let has_side = |mark: Option<&Mark>| {
        mark.is_some_and(|m| m.side.as_deref().is_some_and(|s| !s.is_empty()))
    };
    // american + and − between two points go on the line, the name between them: on neither side
    let voltage = if Mark::written(el.voltage) && !(tikz == "open" && signs) {
        side_of(el.voltage, if source { 1 } else { -1 })
    } else {
        0
    };
    let away = |side: i8| if side == voltage { -side } else { side };
    let has_label = Mark::written(el.label);
    let has_value = el.value.is_some_and(|v| !v.trim().is_empty());
    let mut label = side_of(el.label, 1);
    let mut value = -label;
    if voltage != 0 && ((has_label && label == voltage) || (has_value && value == voltage)) {
        label = -voltage;
        value = -voltage;
    }
    // circuitikz's current keys (measured, TeX Live 2026): i^>, i_<… go after the symbol and i<
    // before; i, i^, i_ and i> after, but before a voltage source, backwards, unless its voltage
    // is v< (then after, below) or voltage dir=RP
    let reversed =
        source && !rp && !(Mark::written(el.voltage) && dir(el.voltage).as_deref() == Some("<"));
    let current = Mark::written(el.current).then(|| {
        let own = side_of(el.current, if source && !rp && !reversed { -1 } else { 1 });
        let way = dir(el.current).filter(|d| !d.is_empty());
        MarkAt {
            side: away(own),
            start: !(has_side(el.current) && way.is_some())
                && ((way.as_deref() == Some("<") && !has_side(el.current)) || reversed),
            back: way.as_deref().map_or(reversed, |d| d == "<"),
            moved: away(own) != own,
        }
    });
    // a flow is after the symbol, as the code writes it, unless it meets the current
    let mut flow = Mark::written(el.flow).then(|| {
        let own = side_of(el.flow, 1);
        MarkAt {
            side: away(own),
            start: false,
            back: dir(el.flow).as_deref() == Some("<"),
            moved: away(own) != own,
        }
    });
    // (on a wire both sit at its middle: the flow goes to the other side)
    if let (Some(flow), Some(current)) = (flow.as_mut(), current)
        && flow.side == current.side
        && !current.start
    {
        if tikz.is_empty() {
            flow.side = -flow.side;
        } else {
            flow.start = true;
        }
        flow.moved = true;
    }
    MarkLayout {
        voltage,
        signs_at: if INNER_SIGNS.contains(&tikz) {
            SignsAt::Inside
        } else if source {
            SignsAt::Beside
        } else {
            SignsAt::Leads
        },
        label,
        value,
        stacked: has_label && has_value && label == value,
        current,
        flow,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::annotate::anchor_for;
    use crate::studios::circuits::model::{CircuitModel, Element};
    use serde_json::{Value, json};

    fn fixture() -> Value {
        serde_json::from_str(include_str!("../../../tests/fixtures/circuits.json"))
            .unwrap_or(Value::Null)
    }

    fn at(spot: Option<MarkAt>) -> Value {
        spot.map_or(
            Value::Null,
            |s| json!({ "side": s.side, "start": s.start, "back": s.back, "moved": s.moved }),
        )
    }

    #[test]
    fn marks_go_where_2_8_put_them() {
        let fixture = fixture();
        let layouts = fixture["layouts"].as_array().cloned().unwrap_or_default();
        assert_eq!(layouts.len(), 432);
        for expected in &layouts {
            let name = expected["name"].as_str().unwrap_or_default();
            let case = fixture["cases"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|case| case["name"] == name)
                .unwrap_or(&Value::Null);
            let model = CircuitModel::read(&case["model"]).unwrap_or_default();
            let Some(Element::Path(el)) = model.elements.first() else {
                panic!("{name}: no part");
            };
            let style =
                CircuitStyle::read(case["style"].as_object().unwrap_or(&serde_json::Map::new()));
            let layout = mark_layout(&el.into(), &style);
            let got = json!({
                "voltage": layout.voltage,
                "signsAt": match layout.signs_at {
                    SignsAt::Inside => "inside",
                    SignsAt::Beside => "beside",
                    SignsAt::Leads => "leads",
                },
                "label": layout.label,
                "value": layout.value,
                "stacked": layout.stacked,
                "current": at(layout.current),
                "flow": at(layout.flow),
            });
            let want = &expected["layout"];
            for key in [
                "voltage", "signsAt", "label", "value", "stacked", "current", "flow",
            ] {
                let wanted = want.get(key).cloned().unwrap_or(Value::Null);
                assert_eq!(got[key], wanted, "{name}: {key} of {el:?}");
            }
        }
    }

    #[test]
    fn pin_letters_sit_where_2_8_put_them() {
        let fixture = fixture();
        let spots = fixture["spots"].as_array().cloned().unwrap_or_default();
        assert_eq!(spots.len(), 32);
        for expected in &spots {
            let turn = Turn {
                rotate: expected["rotate"].as_f64().unwrap_or(0.),
                flip_x: expected["flipX"].as_bool().unwrap_or(false),
                flip_y: false,
            };
            let kind = expected["type"].as_str().unwrap_or_default();
            let got: Vec<Value> = pin_label_spots(kind, turn)
                .iter()
                .map(|spot| {
                    json!({ "pin": spot.pin, "letter": spot.letter, "dir": { "x": spot.dir.x, "y": spot.dir.y },
                        "anchor": anchor_for(spot.dir) })
                })
                .collect();
            assert_eq!(
                crate::format::js_json(&Value::Array(got)),
                crate::format::js_json(&expected["spots"]),
                "{kind} {turn:?}"
            );
        }
    }

    #[test]
    fn a_label_clears_the_outline_whichever_way_the_part_runs() {
        let outline = Outline {
            min_x: -2.,
            max_x: 2.,
            min_y: -1.,
            max_y: 1.,
        };
        let part = PathPart::new(
            "e1".into(),
            "resistor",
            P::new(0., 0.).into(),
            P::new(8., 0.).into(),
        );
        let frame = crate::studios::circuits::geometry::path_frame(P::new(0., 0.), P::new(8., 0.));
        let size = TextSize { w: 2., h: 1. };
        assert_eq!(
            path_label_at(&part, &frame, &outline, 1, size),
            P::new(4., 1.8)
        );
        assert_eq!(
            path_label_at(&part, &frame, &outline, -1, size),
            P::new(4., -1.8)
        );
        assert_eq!(side_name(frame.u, 1), "Above");
        assert_eq!(side_name(P::new(0., 1.), 1), "Left");
        assert!(plus_at_start(None, None) && !plus_at_start(Some("RP"), Some(">")));
        let node = NodePart::new("e2".into(), "nmos", P::new(10., 10.));
        assert_eq!(
            node_name_at(&node, &outline, size, &[2.]),
            P::new(10., 12.8)
        );
    }
}
