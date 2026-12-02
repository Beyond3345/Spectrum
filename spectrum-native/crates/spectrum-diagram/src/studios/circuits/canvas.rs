//! The circuit on the canvas (2.8's `Canvas.tsx` drawing half): parts as TeX drew them in the
//! drawing's style (an outline box until it has), wires, junction dots, and every label sketched
//! where circuitikz puts it, moved clear of the symbols and of each other. Grid steps; the model
//! has y up and the canvas y down.

mod path;

use super::geometry::{
    Locator, PartShape, Turn, measured, place_node_offset, placeholder_box, placeholder_shape,
    wire_path,
};
use super::labels::{Marks, TextSize, mark_layout, node_name_at, pin_texts};
use super::model::{
    CataloguePart, CircuitModel, Element, End, NodePart, PartKind, SubCircuit, SubCircuitPart,
    Wire, variant_key,
};
use super::style::CircuitStyle;
use crate::draw::annotate;
use crate::draw::colour::paint;
use crate::draw::symbols::{Symbol, SymbolStore};
use crate::draw::text::{label_shapes, label_size, plain, script_runs};
use crate::draw::{GRID_PX, Outline, P, f};
use crate::i18n::t;
use crate::scene::{Affine, Dash, Item, Paint, Port, Pt, Rect, Scene, Shape, Stroke};
use spectrum_ui::i18n::diagram::circuits::Key as K;
use std::sync::Arc;

/// A label's height on screen at 100 %, in pixels: 1.1 grid steps, as 2.8 sketched them.
pub const FONT_PX: f32 = 11.;
/// A pin's letter is set smaller.
const PIN_SCALE: f32 = 0.7;

/// A line of the circuit: circuitikz's thin, as the frame's ink.
const WIRE: Stroke = Stroke::INK;
/// A part TeX hasn't drawn yet, and what marks nothing drawn (a voltage between two points).
const GHOST: Stroke = Stroke {
    paint: Paint::Muted,
    width: 1.2,
    dash: Dash::Dashed,
};

/// The symbols a drawing's parts are drawn with: TeX's own in its style once a sheet is back,
/// else 2.8's measurements of them, else a stand-in.
pub struct Shapes<'a> {
    store: &'a SymbolStore,
    /// The style's symbol options: what names it in the store.
    pub options: String,
    /// The measured style nearest the drawing's.
    measured: &'static str,
}

impl<'a> Shapes<'a> {
    pub fn new(style: &CircuitStyle, store: &'a SymbolStore) -> Self {
        let measured = if style.logic == Some("ieee") {
            "american, ieee ports"
        } else {
            style.preset
        };
        Self {
            store,
            options: style.symbol_options(),
            measured,
        }
    }

    /// The part as TeX drew it in this style.
    pub fn symbol(&self, kind: &str, options: &[String]) -> Option<Arc<Symbol>> {
        self.store
            .symbol(&self.options, &variant_key(kind, options))
    }

    /// A part's pins: the drawn symbol's, the catalogue's in its order.
    pub fn shape(&self, kind: &str, options: &[String]) -> PartShape {
        let Some(symbol) = self.symbol(kind, options) else {
            return measured(self.measured, kind)
                .map_or_else(|| placeholder_shape(kind, options), |m| m.shape);
        };
        let stand_in = placeholder_shape(kind, options);
        let drawn = |name: &str| symbol.pins.iter().find(|(pin, _)| pin == name);
        let mut pins: Vec<(String, P)> = stand_in
            .pins
            .into_iter()
            .map(|(name, at)| {
                let at = drawn(&name).map_or(at, |(_, at)| *at);
                (name, at)
            })
            .collect();
        for (name, at) in &symbol.pins {
            if !pins.iter().any(|(have, _)| have == name) {
                pins.push((name.clone(), *at));
            }
        }
        PartShape {
            pins,
            length: symbol.length.or(stand_in.length),
        }
    }

    /// What a part's symbol covers: a node's from its point, a path part's from its middle.
    pub fn outline(&self, part: &CataloguePart, options: &[String]) -> Outline {
        if let Some(symbol) = self.symbol(&part.id, options) {
            return symbol.outline;
        }
        if let Some(measured) = measured(self.measured, &part.id) {
            return measured.outline;
        }
        if part.kind == PartKind::Node {
            return placeholder_box(&part.id);
        }
        let half = placeholder_shape(&part.id, options).length.unwrap_or(4.) / 2.;
        Outline {
            min_x: -half,
            max_x: half,
            min_y: -0.8,
            max_y: 0.8,
        }
    }
}

/// A text's size in grid steps, as [`label_shapes`] draws it `px` high.
pub fn size_of(tex: &str, px: f32) -> TextSize {
    let (w, h) = label_size(&script_runs(tex), f64::from(px / GRID_PX));
    TextSize { w, h }
}

/// Two boxes, each a centre and a size, cover some of the same room.
fn overlap(a: (P, TextSize), b: (P, TextSize)) -> bool {
    (a.0.x - b.0.x).abs() < f64::midpoint(a.1.w, b.1.w) - 1e-6
        && (a.0.y - b.0.y).abs() < f64::midpoint(a.1.h, b.1.h) - 1e-6
}

/// The boxes texts and symbols have taken, so the next label goes clear of them (DC19).
#[derive(Default)]
pub struct Taken {
    /// `(centre, size)` of each.
    boxes: Vec<(P, TextSize)>,
    /// How many of the first are symbols: the rest are labels.
    symbols: usize,
}

impl Taken {
    fn hits(&self, at: P, size: TextSize) -> bool {
        self.boxes.iter().any(|taken| overlap(*taken, (at, size)))
    }

    /// A symbol's place, which no label may cover. Every symbol is blocked before a label goes
    /// down.
    pub fn block(&mut self, outline: (P, P)) {
        let (lo, hi) = outline;
        self.boxes.push((
            P::new(f64::midpoint(lo.x, hi.x), f64::midpoint(lo.y, hi.y)),
            TextSize {
                w: hi.x - lo.x,
                h: hi.y - lo.y,
            },
        ));
        self.symbols = self.boxes.len();
    }

    /// Where a label wanted at `at` goes: there, or as far along `away` as it takes to clear
    /// everything placed before it. The place is then taken.
    // ponytail: straight out along one way, a quarter step at a time, 6 cm at most; a label
    // hemmed in on every side stays where circuitikz puts it
    pub fn place(&mut self, at: P, size: TextSize, away: P) -> P {
        let length = away.x.hypot(away.y);
        let step = if length < 1e-9 {
            P::new(0., 0.25)
        } else {
            P::new(away.x / length * 0.25, away.y / length * 0.25)
        };
        let mut placed = at;
        for _ in 0..96 {
            if !self.hits(placed, size) {
                break;
            }
            placed = placed.plus(step);
        }
        if self.hits(placed, size) {
            placed = at;
        }
        self.boxes.push((placed, size));
        placed
    }

    /// The labels that still cover a symbol or another label.
    #[cfg(test)]
    pub fn overlaps(&self) -> usize {
        let labels = &self.boxes[self.symbols..];
        labels
            .iter()
            .enumerate()
            .filter(|(i, label)| {
                self.boxes
                    .iter()
                    .enumerate()
                    .any(|(j, taken)| j != i + self.symbols && overlap(*taken, **label))
            })
            .count()
    }

    /// Symbols drawn over each other leave a label nowhere clear to go.
    #[cfg(test)]
    pub fn crowded(&self) -> bool {
        let symbols = &self.boxes[..self.symbols];
        symbols
            .iter()
            .enumerate()
            .any(|(i, symbol)| symbols[..i].iter().any(|other| overlap(*other, *symbol)))
    }

    #[cfg(test)]
    pub fn labels(&self) -> usize {
        self.boxes.len() - self.symbols
    }
}

/// One element's drawing as it is built: its shapes and every point they reach.
pub struct Sketch {
    pub shapes: Vec<Shape>,
    pub spots: Vec<P>,
}

impl Sketch {
    fn new() -> Self {
        Self {
            shapes: Vec::new(),
            spots: Vec::new(),
        }
    }

    pub fn line(&mut self, points: &[P], stroke: Stroke, heads: (bool, bool)) {
        self.spots.extend(points);
        self.shapes.push(Shape::Line {
            points: points.iter().map(|p| p.on_canvas()).collect(),
            stroke,
            heads,
        });
    }

    pub fn polygon(&mut self, points: &[P], fill: Option<Paint>, stroke: Option<Stroke>) {
        self.spots.extend(points);
        self.shapes.push(Shape::Polygon {
            points: points.iter().map(|p| p.on_canvas()).collect(),
            fill,
            stroke,
        });
    }

    /// A label centred on `at`.
    pub fn text(&mut self, at: P, tex: &str, px: f32, paint: Paint) {
        self.shapes.extend(label_shapes(at, tex, px, paint));
    }

    /// A label where circuitikz puts it, moved along `away` clear of what's there.
    pub fn label(&mut self, taken: &mut Taken, at: P, tex: &str, px: f32, away: P) {
        let at = taken.place(at, size_of(tex, px), away);
        self.text(at, tex, px, Paint::Ink);
    }

    /// A drawn symbol: its shapes turned and moved as the part is.
    pub fn symbol(&mut self, symbol: &Symbol, onto: &Affine) {
        self.shapes
            .extend(symbol.shapes.iter().map(|shape| shape.transformed(onto)));
    }

    fn bounds(&self, also: &[P]) -> Rect {
        let all: Vec<Pt> = self
            .spots
            .iter()
            .chain(also)
            .map(|p| p.on_canvas())
            .collect();
        Rect::around(&all).unwrap_or(Rect::new(0., 0., 0., 0.))
    }
}

/// The canvas's turn of a symbol drawn about (0, 0) with y down: flipped, turned `degrees`
/// anticlockwise as TikZ turns, scaled, and moved to `at`.
pub fn onto(at: P, degrees: f64, flip: (bool, bool), scale: f64) -> Affine {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (sx, sy) = (
        if flip.0 { -scale } else { scale },
        if flip.1 { -scale } else { scale },
    );
    let at = at.on_canvas();
    Affine {
        a: f(sx * cos),
        b: f(-sx * sin),
        c: f(sy * sin),
        d: f(sy * cos),
        e: at.x,
        f: at.y,
    }
}

/// An outline's corners as a part turned this way has them, from the part's point.
fn corners(outline: &Outline, turn: Turn) -> [P; 4] {
    [
        P::new(outline.min_x, outline.min_y),
        P::new(outline.max_x, outline.min_y),
        P::new(outline.max_x, outline.max_y),
        P::new(outline.min_x, outline.max_y),
    ]
    .map(|p| place_node_offset(turn, p))
}

/// The box round some points: its two opposite corners.
pub fn span(points: &[P]) -> (P, P) {
    let mut lo = P::new(f64::INFINITY, f64::INFINITY);
    let mut hi = P::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in points {
        lo = P::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = P::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    (lo, hi)
}

/// Text's size on the canvas for its font.
fn font_scale(font: Option<&str>) -> f32 {
    match font {
        Some("scriptsize") => 0.7,
        Some("footnotesize") => 0.8,
        Some("small") => 0.9,
        Some("large") => 1.2,
        _ => 1.,
    }
}

/// What every element's drawing needs: the model's places, its symbols and the labels' room.
pub struct Canvas<'a> {
    pub style: &'a CircuitStyle,
    pub shapes: &'a Shapes<'a>,
    pub locator: Locator<'a>,
    pub taken: Taken,
}

impl Canvas<'_> {
    fn ports(&self, el: &Element) -> Vec<Port> {
        self.locator
            .pins(el)
            .into_iter()
            .map(|pin| Port {
                id: pin.pin,
                at: pin.at.on_canvas(),
            })
            .collect()
    }

    /// Text: its words, or a box to find it by while it has none.
    fn words(el: &NodePart) -> Item {
        let mut sketch = Sketch::new();
        let content = plain(el.text.as_deref().unwrap_or_default());
        #[allow(clippy::cast_precision_loss, reason = "a label's characters")]
        let half = (content.chars().count() as f64 * 0.45).max(1.5);
        let box_ = [
            el.at.plus(P::new(-half, -1.2)),
            el.at.plus(P::new(half, -1.2)),
            el.at.plus(P::new(half, 1.2)),
            el.at.plus(P::new(-half, 1.2)),
        ];
        if content.trim().is_empty() {
            sketch.polygon(&box_, None, Some(GHOST));
            sketch.text(el.at, t(K::Text), FONT_PX, Paint::Muted);
        } else {
            let colour = el
                .colour
                .as_deref()
                .filter(|c| !c.is_empty() && *c != "black")
                .map_or(Paint::Ink, paint);
            sketch.text(
                el.at,
                el.text.as_deref().unwrap_or_default(),
                FONT_PX * font_scale(el.font.as_deref()),
                colour,
            );
        }
        Item {
            id: el.id.clone(),
            bounds: sketch.bounds(&box_),
            shapes: sketch.shapes,
            ports: Vec::new(),
            handles: Vec::new(),
            line: false,
        }
    }

    fn node(&mut self, el: &Element, node: &NodePart, part: &CataloguePart) -> Item {
        if !part.draws_symbol() {
            return Self::words(node);
        }
        let mut sketch = Sketch::new();
        let turn = Turn::from(node);
        let outline = self.shapes.outline(part, &node.options);
        let around: Vec<P> = corners(&outline, turn)
            .iter()
            .map(|p| node.at.plus(*p))
            .collect();
        match self.shapes.symbol(&node.kind, &node.options) {
            Some(symbol) => sketch.symbol(
                &symbol,
                &onto(node.at, turn.rotate, (turn.flip_x, turn.flip_y), 1.),
            ),
            None => sketch.polygon(&around, None, Some(GHOST)),
        }
        if let Some(text) = node
            .text
            .as_deref()
            .filter(|t| part.text && !plain(t).trim().is_empty())
        {
            sketch.text(node.at, text, FONT_PX, Paint::Ink);
        }
        // the pin letters, as TikZ's anchor puts each: its near corner an inner sep from the pin
        let px = FONT_PX * PIN_SCALE;
        let mut tops = Vec::new();
        for spot in pin_texts(node) {
            let pin = self.locator.pos(&End::pin(&node.id, &spot.pin));
            let size = size_of(&spot.letter, px);
            let at = P::new(
                pin.x + spot.dir.x * (size.w / 2. + 0.3),
                pin.y + spot.dir.y * (size.h / 2. + 0.3),
            );
            let at = self.taken.place(at, size, spot.dir);
            tops.push(at.y - node.at.y + size.h / 2.);
            sketch.text(at, &spot.letter, px, Paint::Ink);
        }
        // the name above them too
        if let Some(name) = node.name.as_deref().filter(|n| !n.is_empty()) {
            let at = node_name_at(node, &outline, size_of(name, FONT_PX), &tops);
            sketch.label(&mut self.taken, at, name, FONT_PX, P::new(0., 1.));
        }
        Item {
            id: node.id.clone(),
            bounds: sketch.bounds(&around),
            shapes: sketch.shapes,
            ports: self.ports(el),
            handles: Vec::new(),
            line: false,
        }
    }

    /// The points a block's box goes round: its pins, or its parts when it has none.
    fn block_points(def: &SubCircuit) -> Vec<P> {
        let mut points: Vec<P> = def.pins.iter().map(|pin| pin.at).collect();
        if points.is_empty() {
            for el in &def.elements {
                match el {
                    Element::Node(node) => points.push(node.at),
                    Element::Path(path) => {
                        points.extend([path.a.point(), path.b.point()].into_iter().flatten());
                    }
                    Element::Wire(wire) => {
                        points.extend(wire.points.iter().filter_map(End::point));
                    }
                    Element::SubCircuit(sub) => points.push(sub.at),
                    Element::Annotation(_) => {}
                }
            }
        }
        if points.is_empty() {
            points.push(P::default());
        }
        points
    }

    /// A block's box corners, its point and turns applied.
    fn block_corners(def: &SubCircuit, sub: &SubCircuitPart) -> Vec<P> {
        let points = Self::block_points(def);
        let (lo, hi) = self::span(&points);
        let margin = 0.5;
        let (lo, hi) = (
            P::new(lo.x - margin, lo.y - margin),
            P::new(hi.x + margin, hi.y + margin),
        );
        let turn = Turn::from(sub);
        [lo, P::new(hi.x, lo.y), hi, P::new(lo.x, hi.y)]
            .map(|corner| {
                let offset = place_node_offset(turn, corner);
                P::new(sub.at.x + offset.x, sub.at.y + offset.y)
            })
            .to_vec()
    }

    /// A reusable block on the canvas: a box round its pins, its name above and its definition's
    /// within, every pin a port so wires hold on to it.
    fn subcircuit(&mut self, el: &Element, sub: &SubCircuitPart) -> Item {
        let Some(def) = self.locator.definition(sub) else {
            return Item {
                id: sub.id.clone(),
                bounds: Rect::new(0., 0., 0., 0.),
                shapes: Vec::new(),
                ports: self.ports(el),
                handles: Vec::new(),
                line: false,
            };
        };
        let corners = Self::block_corners(def, sub);
        let mut sketch = Sketch::new();
        sketch.polygon(&corners, None, Some(GHOST));
        let (lo, hi) = self::span(&corners);
        let middle = P::new(f64::midpoint(lo.x, hi.x), f64::midpoint(lo.y, hi.y));
        sketch.text(middle, def.title(), FONT_PX, Paint::Muted);
        if let Some(name) = sub.name.as_deref().filter(|n| !n.is_empty()) {
            sketch.label(
                &mut self.taken,
                P::new(middle.x, hi.y + 1.),
                name,
                FONT_PX,
                P::new(0., 1.),
            );
        }
        for pin in &def.pins {
            let offset = place_node_offset(Turn::from(sub), pin.at);
            let at = P::new(sub.at.x + offset.x, sub.at.y + offset.y);
            let (dx, dy) = (at.x - middle.x, at.y - middle.y);
            let length = dx.hypot(dy);
            let away = if length < 1e-9 {
                P::new(0., 1.)
            } else {
                P::new(dx / length, dy / length)
            };
            sketch.text(
                P::new(at.x + away.x * 1.1, at.y + away.y * 1.1),
                &pin.name,
                FONT_PX * PIN_SCALE,
                Paint::Ink,
            );
        }
        let bounds = sketch.bounds(&corners);
        Item {
            id: sub.id.clone(),
            bounds,
            shapes: sketch.shapes,
            ports: self.ports(el),
            handles: Vec::new(),
            line: false,
        }
    }

    fn wire(&mut self, wire: &Wire) -> Item {
        let mut sketch = Sketch::new();
        let ends: Vec<P> = wire.points.iter().map(|p| self.locator.pos(p)).collect();
        let corners = wire_path(&ends, &wire.routes);
        let arrows = wire.arrows.as_deref().unwrap_or_default();
        sketch.line(
            &corners,
            WIRE,
            (
                matches!(arrows, "<-" | "<->"),
                matches!(arrows, "->" | "<->"),
            ),
        );
        // a segment's current or flow, sketched on its first leg as the code writes it
        for (i, pair) in ends.windows(2).enumerate() {
            let (current, flow) = (wire.current(i), wire.flow(i));
            if current.is_none() && flow.is_none() {
                continue;
            }
            let leg = wire_path(pair, &[wire.route(i)]);
            let leg_end = leg.get(1).copied().unwrap_or(pair[1]);
            let frame = super::geometry::path_frame(
                pair[0],
                if leg_end.distance(pair[0]) < 1e-6 {
                    pair[1]
                } else {
                    leg_end
                },
            );
            let layout = mark_layout(
                &Marks {
                    kind: "short",
                    current,
                    flow,
                    ..Marks::default()
                },
                self.style,
            );
            path::marks_on_a_wire(self, &mut sketch, &frame, (current, flow), &layout);
        }
        Item {
            id: wire.id.clone(),
            bounds: sketch.bounds(&[]),
            shapes: sketch.shapes,
            ports: Vec::new(),
            handles: ends
                .iter()
                .enumerate()
                .map(|(i, at)| Port {
                    id: i.to_string(),
                    at: at.on_canvas(),
                })
                .collect(),
            line: true,
        }
    }
}

/// A junction dot: circuitikz's `circ`.
fn dot(at: P) -> Shape {
    let at = at.on_canvas();
    Shape::Ellipse {
        rect: Rect::new(at.x - 0.22, at.y - 0.22, 0.44, 0.44),
        fill: Some(Paint::Ink),
        stroke: None,
    }
}

/// The room every symbol takes, before any label is placed.
fn block_symbols(canvas: &mut Canvas, model: &CircuitModel) {
    for el in &model.elements {
        let Some(part) = el.catalogue().filter(|p| p.draws_symbol()) else {
            continue;
        };
        match el {
            Element::Node(node) => {
                let outline = canvas.shapes.outline(part, &node.options);
                let around = corners(&outline, node.into()).map(|p| node.at.plus(p));
                canvas.taken.block(span(&around));
            }
            Element::Path(path) if part.tikz != "open" => {
                canvas.taken.block(path::symbol_span(canvas, path, part));
            }
            _ => {}
        }
    }
    for el in &model.elements {
        if let Element::SubCircuit(sub) = el
            && let Some(def) = model.subcircuit(&sub.kind)
        {
            canvas.taken.block(span(&Canvas::block_corners(def, sub)));
        }
    }
}

/// The circuit as the canvas draws it: fills behind, wires, parts, dots, then annotations over.
pub fn scene(model: &CircuitModel, style: &CircuitStyle, shapes: &Shapes) -> Scene {
    drawn(model, style, shapes).0
}

/// The scene, and the room its symbols and labels took.
pub fn drawn(model: &CircuitModel, style: &CircuitStyle, shapes: &Shapes) -> (Scene, Taken) {
    let shape_of = |kind: &str, options: &[String]| shapes.shape(kind, options);
    let mut canvas = Canvas {
        style,
        shapes,
        locator: Locator::new(model, &shape_of),
        taken: Taken::default(),
    };
    block_symbols(&mut canvas, model);
    let mut items: Vec<Item> = Vec::new();
    let annotations = |behind: bool| {
        model
            .annotations()
            .filter(move |a| !a.points.is_empty() && annotate::is_behind(a) == behind)
            .map(annotate::item)
    };
    items.extend(annotations(true));
    for el in &model.elements {
        if let Element::Wire(wire) = el
            && wire.points.len() > 1
        {
            items.push(canvas.wire(wire));
        }
    }
    for el in &model.elements {
        match (el, el.catalogue()) {
            (Element::Path(p), Some(part)) => items.push(path::item(&mut canvas, el, p, part)),
            (Element::Node(n), Some(part)) => items.push(canvas.node(el, n, part)),
            (Element::SubCircuit(sub), _) => items.push(canvas.subcircuit(el, sub)),
            _ => {}
        }
    }
    for junction in &model.junctions {
        let at = canvas.locator.pos(junction);
        let on = at.on_canvas();
        let home = junction
            .part()
            .and_then(|id| items.iter().position(|item| item.id == id))
            .or_else(|| {
                items
                    .iter()
                    .position(|item| item.bounds.grown(0.05).contains(on))
            });
        if let Some(item) = home.and_then(|i| items.get_mut(i)) {
            item.shapes.push(dot(at));
        }
    }
    items.extend(annotations(false));
    (Scene { items }, canvas.taken)
}

/// A part's small drawing for the parts list: its symbol fitted into the 40 × 16 box, or nothing
/// until TeX has drawn it.
pub fn glyph(shapes: &Shapes, part: &CataloguePart) -> Vec<Shape> {
    // circuitikz's open draws nothing, so its thumbnail is what it marks
    if part.tikz == "open" {
        return vec![Shape::Text {
            at: Pt::new(20., 8.),
            text: "+ v −".into(),
            size: 10.,
            paint: Paint::Ink,
            backed: false,
        }];
    }
    let Some(symbol) = shapes.symbol(&part.id, &[]) else {
        return Vec::new();
    };
    let o = symbol.outline;
    let (w, h) = ((o.max_x - o.min_x).max(0.1), (o.max_y - o.min_y).max(0.1));
    let scale = (36. / w).min(14. / h);
    // the middle of what it covers to the middle of the box
    let centre = P::new(
        f64::midpoint(o.min_x, o.max_x),
        f64::midpoint(o.min_y, o.max_y),
    );
    let fit = Affine {
        a: f(scale),
        b: 0.,
        c: 0.,
        d: f(scale),
        e: 20. - f(centre.x * scale),
        f: 8. + f(centre.y * scale),
    };
    // widths and sizes are pixels at 100 %, where a grid step is GRID_PX
    let thin = |stroke: Stroke| Stroke {
        width: (stroke.width / GRID_PX).max(0.9),
        ..stroke
    };
    symbol
        .shapes
        .iter()
        .map(|shape| match shape.transformed(&fit) {
            Shape::Path {
                segments,
                fill,
                stroke,
            } => Shape::Path {
                segments,
                fill,
                stroke: stroke.map(thin),
            },
            Shape::Polygon {
                points,
                fill,
                stroke,
            } => Shape::Polygon {
                points,
                fill,
                stroke: stroke.map(thin),
            },
            Shape::Text {
                at,
                text,
                size,
                paint,
                backed,
            } => Shape::Text {
                at,
                text,
                size: (size / GRID_PX).max(5.),
                paint,
                backed,
            },
            other => other,
        })
        .collect()
}

/// A box round a segment, a little across it: where a part Zap hasn't is drawn as a block.
pub fn block_box(a: P, b: P) -> (P, P) {
    let frame = super::geometry::path_frame(a, b);
    let across = P::new(-frame.u.y * 0.6, frame.u.x * 0.6);
    let along = P::new(frame.u.x * 0.5, frame.u.y * 0.5);
    let (a, b) = (a.minus(along), b.plus(along));
    let corners = [
        a.plus(across),
        a.minus(across),
        b.plus(across),
        b.minus(across),
    ];
    span(&corners)
}

#[cfg(test)]
mod tests;
