//! Selection transforms and positioning through the studio's inspector commands.

use super::default_dir;
use super::geometry::holds;
use super::model::{FlowBox, FlowModel, Side, move_to, set};
use crate::format::js_round;
use crate::i18n::words;
use crate::studio::Command;
use serde_json::{Value, json};
use spectrum_ui::i18n::diagram::graphs::Key as K;

const COMMANDS: [(&str, &str, usize); 8] = [
    ("turn-left", "Turn left", 1),
    ("turn-right", "Turn right", 1),
    ("flip-horizontal", "Flip horizontally", 1),
    ("flip-vertical", "Flip vertically", 1),
    ("align-horizontal", "Align horizontally", 2),
    ("align-vertical", "Align vertically", 2),
    ("distribute-horizontal", "Distribute horizontally", 3),
    ("distribute-vertical", "Distribute vertically", 3),
];

pub(super) fn commands(model: &FlowModel, ids: &[String]) -> Vec<Command> {
    let count = model.boxes.iter().filter(|b| ids.contains(&b.id)).count();
    COMMANDS
        .iter()
        .filter(|(_, _, min)| count >= *min)
        .map(|(id, label, _)| Command {
            id: (*id).into(),
            label: words::<K>(label).into(),
            key: None,
        })
        .collect()
}

pub(super) fn run(model: &mut Value, ids: &[String], cmd: &str) -> bool {
    let Ok(read) = FlowModel::read(model) else {
        return false;
    };
    let boxes: Vec<_> = read.boxes.iter().filter(|b| ids.contains(&b.id)).collect();
    let Some((_, _, min)) = COMMANDS.iter().find(|(id, _, _)| *id == cmd) else {
        return false;
    };
    if boxes.len() < *min {
        return false;
    }
    match cmd {
        "align-horizontal" => position(model, boxes, false, false),
        "align-vertical" => position(model, boxes, true, false),
        "distribute-horizontal" => position(model, boxes, true, true),
        "distribute-vertical" => position(model, boxes, false, true),
        _ => turn(model, &read, &boxes, ids, cmd),
    }
}

fn position(model: &mut Value, mut boxes: Vec<&FlowBox>, x_axis: bool, distribute: bool) -> bool {
    let centre = |b: &FlowBox| {
        if x_axis {
            b.x + b.w / 2.
        } else {
            b.y + b.h / 2.
        }
    };
    boxes.sort_by(|a, b| centre(a).total_cmp(&centre(b)));
    let Some((first, last)) = boxes.first().zip(boxes.last()) else {
        return false;
    };
    let (start, end) = (centre(first), centre(last));
    let steps = u32::try_from(boxes.len() - 1).unwrap_or(u32::MAX);
    let destinations: std::collections::HashMap<_, _> = (0..=steps)
        .zip(boxes)
        .map(|(i, b)| {
            let at = if distribute {
                start + (end - start) * f64::from(i) / f64::from(steps)
            } else {
                start.midpoint(end)
            };
            let target = if x_axis {
                (at - b.w / 2., b.y)
            } else {
                (b.x, at - b.h / 2.)
            };
            (b.id.as_str(), target)
        })
        .collect();
    move_to(model, |b| destinations.get(b.id.as_str()).copied())
}

/// 2.8's selection transform, including directions stored on its boxes and links.
fn turn(
    model: &mut Value,
    read: &FlowModel,
    boxes: &[&FlowBox],
    ids: &[String],
    cmd: &str,
) -> bool {
    let centre = |start: fn(&FlowBox) -> f64, end: fn(&FlowBox) -> f64| {
        let lo = boxes.iter().map(|b| start(b)).fold(f64::INFINITY, f64::min);
        let hi = boxes
            .iter()
            .map(|b| end(b))
            .fold(f64::NEG_INFINITY, f64::max);
        lo.midpoint(hi)
    };
    let (cx, cy) = (
        centre(|b| b.x, |b| b.x + b.w),
        centre(|b| b.y, |b| b.y + b.h),
    );
    let transform = |(x, y): (f64, f64)| match cmd {
        "turn-left" => (y, -x),
        "turn-right" => (-y, x),
        "flip-horizontal" => (-x, y),
        _ => (x, -y),
    };
    let side = |s: Side| {
        let (x, y) = transform(s.direction());
        if x > 0. {
            Side::Right
        } else if x < 0. {
            Side::Left
        } else if y > 0. {
            Side::Bottom
        } else {
            Side::Top
        }
    };
    let quarter = matches!(cmd, "turn-left" | "turn-right");
    let mut changed = false;
    for b in boxes {
        let (x, y) = transform((b.x + b.w / 2. - cx, b.y + b.h / 2. - cy));
        let (w, h) = if quarter && (holds(&b.shape) || b.shape == "gain") {
            (b.h, b.w)
        } else {
            (b.w, b.h)
        };
        for (field, value) in [
            ("x", js_round(cx + x - w / 2.)),
            ("y", js_round(cy + y - h / 2.)),
            ("w", w),
            ("h", h),
        ] {
            changed |= set(model, "boxes", &b.id, field, Some(json!(value)));
        }
        if let Some(initial) = b.initial {
            changed |= set(
                model,
                "boxes",
                &b.id,
                "initial",
                Some(json!(side(initial).id())),
            );
        }
        if matches!(b.shape.as_str(), "swimlane" | "gain") {
            let default = default_dir(&b.shape);
            let dir = side(b.dir.unwrap_or(default));
            changed |= set(
                model,
                "boxes",
                &b.id,
                "dir",
                (dir != default).then(|| json!(dir.id())),
            );
        }
    }
    for l in &read.links {
        let (a, b) = (ids.contains(&l.from), ids.contains(&l.to));
        for (selected, field, was) in [(a, "fromSide", l.from_side), (b, "toSide", l.to_side)] {
            if selected {
                changed |= set(model, "links", &l.id, field, Some(json!(side(was).id())));
            }
        }
        if a && b
            && !quarter
            && let Some(label_side @ ("left" | "right")) = l.label_side.as_deref()
        {
            changed |= set(
                model,
                "links",
                &l.id,
                "labelSide",
                Some(json!(if label_side == "left" {
                    "right"
                } else {
                    "left"
                })),
            );
        }
    }
    changed
}
