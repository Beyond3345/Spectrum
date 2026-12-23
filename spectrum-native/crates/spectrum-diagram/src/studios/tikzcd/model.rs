//! The commutative diagram's model (2.8's `diagram/modes/tikzcd/code.ts`): maths objects on a grid
//! of rows and columns, and labelled arrows between them. The JSON is 2.8's own, so a
//! `spectrum-diagram v1` file opens unchanged and 2.8 still reads what this build writes. Two
//! arrow keys go beyond 2.8 (`dotted` and `bend`), written only when set.

use crate::studios::kit::js_space;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[allow(clippy::trivially_copy_pass_by_ref, reason = "serde's signature")]
fn is_false(value: &bool) -> bool {
    !*value
}

/// A maths object in one cell of the grid (`$…$` not included).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Cell {
    pub id: String,
    pub row: i64,
    pub col: i64,
    #[serde(default)]
    pub text: String,
}

impl Cell {
    pub fn new(id: impl Into<String>, row: i64, col: i64, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            row,
            col,
            text: text.into(),
        }
    }
}

/// An arrow's kind besides the plain one: ⇒ (`Rightarrow`), ↦ (`mapsto`), = (`equal`), ↣
/// (`tail`) and ⇀ (`harpoon`).
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Double,
    Mapsto,
    Equal,
    Tail,
    Harpoon,
}

impl Kind {
    /// The word tikz-cd takes in an arrow's options.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Double => "Rightarrow",
            Self::Mapsto => "mapsto",
            Self::Equal => "equal",
            Self::Tail => "tail",
            Self::Harpoon => "harpoon",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "Rightarrow" => Self::Double,
            "mapsto" => Self::Mapsto,
            "equal" => Self::Equal,
            "tail" => Self::Tail,
            "harpoon" => Self::Harpoon,
            _ => return None,
        })
    }
}

/// Where an arrow to the same object goes round: above it (tikz-cd's own side), to its right,
/// below it or to its left.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Loop {
    Above,
    Right,
    Below,
    Left,
}

impl Loop {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Above => "above",
            Self::Right => "right",
            Self::Below => "below",
            Self::Left => "left",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "above" => Self::Above,
            "right" => Self::Right,
            "below" => Self::Below,
            "left" => Self::Left,
            _ => return None,
        })
    }
}

/// A parallel arrow moved a little to its left or right, as each of two arrows between the same
/// objects is.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Shift {
    Left,
    Right,
}

impl Shift {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "left" => Self::Left,
            "right" => Self::Right,
            _ => return None,
        })
    }
}

/// An arrow bowed to one side instead of shifted straight (`bend left`, `bend right`); 3.0's own
/// way of telling two arrows between the same objects apart.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Bend {
    Left,
    Right,
}

impl Bend {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "left" => Self::Left,
            "right" => Self::Right,
            _ => return None,
        })
    }
}

/// A label's side as the arrow runs: tikz-cd's default (no swap) is on the arrow's left, which is
/// above a rightward arrow and to the right of a downward one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    Above,
    Below,
    Left,
    Right,
}

impl Side {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Above => "Above",
            Self::Below => "Below",
            Self::Left => "Left",
            Self::Right => "Right",
        }
    }
}

/// An arrow between two objects, or from one to itself.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the drawing's JSON has one key for each flag"
)]
pub struct Arrow {
    pub id: String,
    pub from: String,
    pub to: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The label on the other side (below a rightward arrow).
    #[serde(default, skip_serializing_if = "is_false")]
    pub swap: bool,
    /// The tail curls into a hook (↪).
    #[serde(default, skip_serializing_if = "is_false")]
    pub hook: bool,
    /// Two heads (↠).
    #[serde(default, rename = "twoHeads", skip_serializing_if = "is_false")]
    pub two_heads: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub dashed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<Kind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shift: Option<Shift>,
    /// Where a loop goes round; `None` is above, as 2.8's `connect` keeps it.
    #[serde(default, rename = "loop", skip_serializing_if = "Option::is_none")]
    pub loop_side: Option<Loop>,
    /// 3.0's dotted arrows (tikz-cd's `dotted`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub dotted: bool,
    /// 3.0's bowed arrows; `None` is straight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bend: Option<Bend>,
}

impl Arrow {
    /// A plain arrow between two objects, as 2.8's `connect` starts one.
    pub fn new(id: impl Into<String>, from: impl Into<String>, to: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            from: from.into(),
            to: to.into(),
            ..Self::default()
        }
    }
}

/// How many rows or columns past the other objects one can be put.
const FAR: i64 = 50;

/// The drawing: its objects and its arrows.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Model {
    #[serde(default)]
    pub cells: Vec<Cell>,
    #[serde(default)]
    pub arrows: Vec<Arrow>,
}

impl Model {
    /// 2.8's model JSON, read.
    ///
    /// # Errors
    /// The drawing isn't the shape this mode saves (a cell without a row, an unknown arrow kind).
    pub fn read(value: &Value) -> Result<Self, String> {
        serde_json::from_value(value.clone()).map_err(|error| error.to_string())
    }

    /// The model as 2.8's JSON: unset keys left out, as `JSON.stringify` leaves them.
    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or_default()
    }

    pub fn cell(&self, id: &str) -> Option<&Cell> {
        self.cells.iter().find(|cell| cell.id == id)
    }

    pub fn cell_at(&self, row: i64, col: i64) -> Option<&Cell> {
        self.cells
            .iter()
            .find(|cell| cell.row == row && cell.col == col)
    }

    /// Puts an object in a cell, at most [`FAR`] from the others: the code has a line for every
    /// row between two objects. One already there changes places with it, as a cell holds one.
    pub fn place(&mut self, id: &str, row: i64, col: i64) {
        let Some(was) = self.cell(id).map(|cell| (cell.row, cell.col)) else {
            return;
        };
        let others = || self.cells.iter().filter(|cell| cell.id != id);
        let near = |to: i64, at: fn(&Cell) -> i64| {
            let low = others().map(at).min().unwrap_or(0);
            let high = others().map(at).max().unwrap_or(0);
            to.clamp(low.saturating_sub(FAR), high.saturating_add(FAR))
        };
        let to = (near(row, |cell| cell.row), near(col, |cell| cell.col));
        for cell in &mut self.cells {
            if cell.id == id {
                (cell.row, cell.col) = to;
            } else if (cell.row, cell.col) == to {
                (cell.row, cell.col) = was;
            }
        }
    }

    pub fn next_cell_id(&self) -> String {
        next_id("c", self.cells.iter().map(|cell| cell.id.as_str()))
    }

    pub fn next_arrow_id(&self) -> String {
        next_id("a", self.arrows.iter().map(|arrow| arrow.id.as_str()))
    }

    /// 2.8's `cdNeedsVersion5`: a kind, a shift, a loop or 3.0's dotted and bowed arrows are newer
    /// than the builds that wrote version 1.
    pub fn needs_version5(&self) -> bool {
        self.arrows.iter().any(|arrow| {
            arrow.kind.is_some()
                || arrow.shift.is_some()
                || arrow.dotted
                || arrow.bend.is_some()
                || arrow.from == arrow.to
        })
    }
}

/// 2.8's `nextId`: one past the largest number an id with this prefix takes (`c3` gives `c4`).
pub fn next_id<'a>(prefix: &str, taken: impl Iterator<Item = &'a str>) -> String {
    let mut largest = 0u64;
    for id in taken {
        let Some(number) = id.strip_prefix(prefix) else {
            continue;
        };
        if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if let Ok(number) = number.parse::<u64>() {
            largest = largest.max(number);
        }
    }
    format!("{prefix}{}", largest.saturating_add(1))
}

/// JavaScript's `String.prototype.trim`.
pub(crate) fn js_trim(text: &str) -> &str {
    text.trim_matches(js_space)
}

/// tikz-cd's direction letters from one cell to another: `r`, `dd`, `rrdd`.
pub fn direction(from: &Cell, to: &Cell) -> String {
    let cols = to.col - from.col;
    let rows = to.row - from.row;
    let mut out = String::new();
    for _ in 0..usize::try_from(cols.unsigned_abs()).unwrap_or(0) {
        out.push(if cols > 0 { 'r' } else { 'l' });
    }
    for _ in 0..usize::try_from(rows.unsigned_abs()).unwrap_or(0) {
        out.push(if rows > 0 { 'd' } else { 'u' });
    }
    out
}

/// The two sides an arrow's label can go, named as the arrow runs (`("above", Above)`: its left).
pub fn label_sides(arrow: &Arrow, model: &Model) -> [(&'static str, Side); 2] {
    #[allow(
        clippy::cast_precision_loss,
        reason = "a grid's rows and columns are far below 2^53"
    )]
    let u = match (model.cell(&arrow.from), model.cell(&arrow.to)) {
        (Some(from), Some(to)) => (
            to.col.saturating_sub(from.col) as f64,
            from.row.saturating_sub(to.row) as f64,
        ),
        _ => (1., 0.),
    };
    [("above", side_name(u, 1)), ("below", side_name(u, -1))]
}

/// `sideName`: which way a unit vector's left (or right) points, in a drawing whose y goes up.
fn side_name(u: (f64, f64), side: i8) -> Side {
    let n = (-u.1 * f64::from(side), u.0 * f64::from(side));
    if n.1.abs() >= n.0.abs() - 1e-9 {
        if n.1 > 0. { Side::Above } else { Side::Below }
    } else if n.0 < 0. {
        Side::Left
    } else {
        Side::Right
    }
}

/// Where the canvas's hook at an arrow's tail `p` ends, its direction `u` a unit vector (y down):
/// 8 px to the arrow's left, above a rightward arrow.
pub fn hook_end(p: [f64; 2], u: [f64; 2]) -> [f64; 2] {
    [p[0] + u[1] * 8., p[1] - u[0] * 8.]
}

/// 2.8's `connectCd`: a new arrow, or a loop round the side it was drawn from. A second arrow
/// between the same two objects, either way, shifts both apart.
pub fn connect(model: &Model, from: &str, to: &str, loop_side: Option<Loop>) -> Model {
    let mut arrows = model.arrows.clone();
    let id = model.next_arrow_id();
    if from == to {
        let mut arrow = Arrow::new(id, from, to);
        arrow.loop_side = loop_side.filter(|side| *side != Loop::Above);
        arrows.push(arrow);
        return Model {
            cells: model.cells.clone(),
            arrows,
        };
    }
    let same = |arrow: &Arrow| arrow.from == from && arrow.to == to;
    let back = |arrow: &Arrow| arrow.from == to && arrow.to == from;
    let paired = arrows.iter().any(|arrow| same(arrow) || back(arrow));
    for arrow in &mut arrows {
        if (same(arrow) || back(arrow)) && arrow.shift.is_none() {
            arrow.shift = Some(Shift::Left);
        }
    }
    let mut arrow = Arrow::new(id, from, to);
    if paired {
        if model.arrows.iter().any(same) {
            // the one on the right, going the same way, has its label on that side too
            arrow.shift = Some(Shift::Right);
            arrow.swap = true;
        } else {
            arrow.shift = Some(Shift::Left);
        }
    }
    arrows.push(arrow);
    Model {
        cells: model.cells.clone(),
        arrows,
    }
}

/// 2.8's `copyCd`: the selected objects, and the arrows between them.
pub fn copy(model: &Model, ids: &[String]) -> Model {
    let cells: Vec<Cell> = model
        .cells
        .iter()
        .filter(|cell| ids.contains(&cell.id))
        .cloned()
        .collect();
    let kept = |id: &str| cells.iter().any(|cell| cell.id == id);
    Model {
        arrows: model
            .arrows
            .iter()
            .filter(|arrow| kept(&arrow.from) && kept(&arrow.to))
            .cloned()
            .collect(),
        cells,
    }
}

/// 2.8's `pasteCd`: the copied drawing back in with new ids, in the fewest columns to the right
/// that are free for all of it. Gives the drawing and the ids to select.
pub fn paste(model: &Model, copied: &Model) -> (Model, Vec<String>) {
    if copied.cells.is_empty() {
        return (model.clone(), Vec::new());
    }
    let taken: HashSet<(i64, i64)> = model
        .cells
        .iter()
        .map(|cell| (cell.row, cell.col))
        .collect();
    let mut shift = 1i64;
    while copied
        .cells
        .iter()
        .any(|cell| taken.contains(&(cell.row, cell.col.saturating_add(shift))))
    {
        shift = shift.saturating_add(1);
    }
    let mut cells = model.cells.clone();
    let mut arrows = model.arrows.clone();
    let mut renamed: HashMap<String, String> = HashMap::new();
    let mut added = Vec::new();
    for cell in &copied.cells {
        let id = next_id("c", cells.iter().map(|cell| cell.id.as_str()));
        renamed.insert(cell.id.clone(), id.clone());
        cells.push(Cell {
            row: cell.row,
            col: cell.col.saturating_add(shift),
            text: cell.text.clone(),
            id: id.clone(),
        });
        added.push(id);
    }
    for arrow in &copied.arrows {
        let (Some(from), Some(to)) = (renamed.get(&arrow.from), renamed.get(&arrow.to)) else {
            continue;
        };
        let id = next_id("a", arrows.iter().map(|arrow| arrow.id.as_str()));
        arrows.push(Arrow {
            id: id.clone(),
            from: from.clone(),
            to: to.clone(),
            ..arrow.clone()
        });
        added.push(id);
    }
    (Model { cells, arrows }, added)
}

/// 2.8's `removeCd`: the drawing without these items, and without an arrow left hanging on one.
pub fn remove(model: &Model, ids: &[String]) -> Model {
    let cells: Vec<Cell> = model
        .cells
        .iter()
        .filter(|cell| !ids.contains(&cell.id))
        .cloned()
        .collect();
    let kept = |id: &str| cells.iter().any(|cell| cell.id == id);
    Model {
        arrows: model
            .arrows
            .iter()
            .filter(|arrow| !ids.contains(&arrow.id) && kept(&arrow.from) && kept(&arrow.to))
            .cloned()
            .collect(),
        cells,
    }
}
