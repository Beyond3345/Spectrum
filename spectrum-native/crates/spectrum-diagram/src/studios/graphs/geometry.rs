//! Shape geometry shared by the Graphs canvas and both code writers.

use super::model::{FlowBox, Side};
use crate::format::js_round;

/// Shapes whose text is maths, written without `$`.
pub(super) const MATHS_SHAPES: [&str; 5] = ["maths", "state", "accepting", "operator", "gain"];
/// Shapes as wide as they are tall.
pub(super) const ROUND_SHAPES: [&str; 4] = ["circle", "state", "accepting", "operator"];

/// Shapes that can have a start arrow.
pub(super) fn state_shape(shape: &str) -> bool {
    shape == "state" || shape == "accepting"
}

/// Shapes that hold the boxes in them: drawn first, under them.
pub(super) fn holds(shape: &str) -> bool {
    shape == "container" || shape == "swimlane"
}

/// How far a bent arrow turns from the straight line, in degrees.
pub(super) const BEND: i32 = 20;
/// How far along its arrow a summing junction's sign sits, near the end it goes into.
pub(super) const SIGN_AT: f64 = 0.85;
/// How deep a swimlane's title band is, in grid units.
pub(super) const BAND: f64 = 3.;

/// 2.8's `drawingOrder`: containers and swimlanes first, so the boxes in them are drawn over them.
pub(super) fn drawing_order(boxes: &[FlowBox]) -> Vec<&FlowBox> {
    let held: Vec<&FlowBox> = boxes.iter().filter(|b| holds(&b.shape)).collect();
    held.into_iter()
        .chain(boxes.iter().filter(|b| !holds(&b.shape)))
        .collect()
}

/// The corners of the shapes drawn as a polygon, in grid units, y down (2.8's `polygonOf`).
pub(super) fn polygon_of(b: &FlowBox) -> Option<Vec<(f64, f64)>> {
    const MANUAL_INPUT: [(f64, f64); 4] = [(0., 0.25), (1., 0.), (1., 1.), (0., 1.)];
    const OFF_PAGE: [(f64, f64); 5] = [(0., 0.), (1., 0.), (1., 0.6), (0.5, 1.), (0., 0.6)];
    const GAIN_RIGHT: [(f64, f64); 3] = [(0., 0.), (1., 0.5), (0., 1.)];
    const GAIN_LEFT: [(f64, f64); 3] = [(1., 0.), (0., 0.5), (1., 1.)];
    const GAIN_BOTTOM: [(f64, f64); 3] = [(0., 0.), (1., 0.), (0.5, 1.)];
    const GAIN_TOP: [(f64, f64); 3] = [(0.5, 0.), (1., 1.), (0., 1.)];
    let corners: &[(f64, f64)] = match b.shape.as_str() {
        "gain" => match b.dir.unwrap_or(Side::Right) {
            Side::Right => &GAIN_RIGHT,
            Side::Left => &GAIN_LEFT,
            Side::Bottom => &GAIN_BOTTOM,
            Side::Top => &GAIN_TOP,
        },
        "manualInput" => &MANUAL_INPUT,
        "offPage" => &OFF_PAGE,
        _ => return None,
    };
    Some(
        corners
            .iter()
            .map(|(fx, fy)| (b.x + fx * b.w, b.y + fy * b.h))
            .collect(),
    )
}

/// A swimlane's title band: the line that closes it off and where its title goes, in grid units,
/// and how the title turns (degrees anticlockwise) to read along the band (2.8's `bandOf`).
pub(super) struct Band {
    pub line: [(f64, f64); 2],
    pub title: (f64, f64),
    pub rotate: i32,
}

pub(super) fn band_of(b: &FlowBox) -> Band {
    let (cx, cy) = (b.x + b.w / 2., b.y + b.h / 2.);
    match b.dir.unwrap_or(Side::Top) {
        Side::Top => Band {
            line: [(b.x, b.y + BAND), (b.x + b.w, b.y + BAND)],
            title: (cx, b.y + BAND / 2.),
            rotate: 0,
        },
        Side::Bottom => Band {
            line: [(b.x, b.y + b.h - BAND), (b.x + b.w, b.y + b.h - BAND)],
            title: (cx, b.y + b.h - BAND / 2.),
            rotate: 0,
        },
        Side::Left => Band {
            line: [(b.x + BAND, b.y), (b.x + BAND, b.y + b.h)],
            title: (b.x + BAND / 2., cy),
            rotate: 90,
        },
        Side::Right => Band {
            line: [(b.x + b.w - BAND, b.y), (b.x + b.w - BAND, b.y + b.h)],
            title: (b.x + b.w - BAND / 2., cy),
            rotate: -90,
        },
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "cell counts are bounded integers"
)]
pub(super) fn dividers(b: &FlowBox) -> impl Iterator<Item = f64> + use<> {
    let cells = js_round(b.cells.unwrap_or(4.)).clamp(1., 10_000.) as usize;
    let (y, h) = (b.y, b.h);
    (1..cells).map(move |cell| y + h * cell as f64 / cells as f64)
}

/// The part of the canvas box occupied by its title band, limited to the box's size.
pub(super) fn band_area(b: &FlowBox) -> (f64, f64, f64, f64) {
    let depth = BAND.min(b.w).min(b.h);
    match b.dir.unwrap_or(Side::Top) {
        Side::Top => (0., 0., b.w, depth),
        Side::Bottom => (0., b.h - depth, b.w, depth),
        Side::Left => (0., 0., depth, b.h),
        Side::Right => (b.w - depth, 0., depth, b.h),
    }
}
