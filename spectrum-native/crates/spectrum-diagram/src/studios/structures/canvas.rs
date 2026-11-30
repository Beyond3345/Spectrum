//! The structure on the canvas: the scene the export writes (`draw.rs`), drawn as the frame's
//! shapes. One canvas unit is one of the drawing's length units (y down), so a joint dragged a
//! grid step moves a grid step; text, arrows and symbols keep the size they print at beside it.
//! ponytail: a load's band and the force diagrams are drawn as outlines, not filled (a fill in
//! the drawing's own colour would hide the dark canvas's light ink); the preview shows the fills.

use super::draw::{Ink, Item, Own, StructStyle, build_scene, fit_scale, read_style};
use super::model::{Model, Part, bend_of, bend_peak};
use super::solve::solve;
use super::symbols::{Fill, SymbolShape, symbol};
use crate::format::Drawing;
use crate::scene::{
    Dash, GridSpec, Item as SceneItem, Paint, Port, Pt, Rect, Scene, Seg, Shape, Stroke,
};
use crate::studios::kit::labels::text_box;
use crate::studios::kit::{P, Thickness, colour_paint, cubic_points};
use crate::units::units_as_text;
use std::f64::consts::PI;

/// Screen pixels in a centimetre of paper at 100 % (2.8's).
const PX_PER_CM: f64 = 36.;
const PT_PX: f64 = PX_PER_CM / 28.452_755_9;
/// `\footnotesize` in pt.
const TEXT_PT: f64 = 8.;
/// How close a click or a drop counts as on a joint or a member, in screen pixels at 100 %.
const SNAP_PX: f64 = 8.;

#[allow(
    clippy::cast_possible_truncation,
    reason = "a drawing's lengths, far inside f32"
)]
const fn f(value: f64) -> f32 {
    value as f32
}

/// Screen pixels to one of the drawing's length units at 100 %.
fn px_per_unit(style: &StructStyle) -> f64 {
    PX_PER_CM * style.units.canvas_cm
}

pub(super) fn grid(drawing: &Drawing) -> GridSpec {
    let style = read_style(drawing.style());
    let step = style.units.grids[style.grid.min(3)];
    GridSpec {
        unit: f(px_per_unit(&style)),
        snap: f(step),
        dots: f(step),
        major: Some(f(style.units.grids[3].max(5. * step))),
        origin: false,
    }
}

/// How near a point counts as on a joint or a member, in the drawing's units.
pub(super) fn tolerance(drawing: &Drawing) -> f64 {
    SNAP_PX / px_per_unit(&read_style(drawing.style()))
}

/// A label's TeX as the canvas shows it.
fn shown(tex: &str) -> String {
    const NAMES: [(&str, &str); 8] = [
        ("\\Delta", "Δ"),
        ("\\delta", "δ"),
        ("\\theta", "θ"),
        ("\\alpha", "α"),
        ("\\times", "×"),
        ("\\max", "max"),
        ("\\,", " "),
        ("\\%", "%"),
    ];
    let mut text = units_as_text(tex);
    for (name, with) in NAMES {
        text = text.replace(name, with);
    }
    text.chars()
        .filter(|c| !matches!(c, '$' | '{' | '}' | '_' | '^' | '\\'))
        .collect()
}

fn width_pt(ink: Ink, own: &Own) -> f64 {
    match &own.width {
        Some(Thickness::Pt(pt)) => *pt,
        Some(Thickness::Named(name)) => match name.as_str() {
            "ultra thin" => 0.1,
            "very thin" => 0.2,
            "semithick" => 0.6,
            "thick" => 0.8,
            "very thick" => 1.2,
            "ultra thick" => 1.6,
            _ => 0.4,
        },
        None => match ink {
            Ink::Member => 1.2,
            Ink::Bar | Ink::Zero => 0.9,
            Ink::Load => 0.6,
            Ink::Reaction | Ink::Force | Ink::Cut => 0.8,
            Ink::Dimension => 0.3,
            Ink::Line | Ink::Faint | Ink::Axis | Ink::Chord => 0.4,
        },
    }
}

/// What turns the scene's centimetres into the canvas's units.
struct Painter {
    /// Centimetres a drawing unit.
    scale: f64,
    /// Screen pixels a centimetre of the scene shows as, over the paper's own.
    zoom: f64,
}

impl Painter {
    fn at(&self, p: P) -> Pt {
        Pt::new(f(p.x / self.scale), f(-p.y / self.scale))
    }

    fn stroke(&self, ink: Ink, own: &Own) -> Stroke {
        Stroke {
            paint: match (&own.colour, ink) {
                (Some(colour), _) => colour_paint(colour),
                (None, Ink::Faint | Ink::Chord) => Paint::Muted,
                (None, _) => Paint::Ink,
            },
            width: f((width_pt(ink, own) * PT_PX * self.zoom).max(0.6)),
            dash: if matches!(ink, Ink::Zero | Ink::Cut | Ink::Chord) {
                Dash::Dashed
            } else {
                Dash::Solid
            },
        }
    }

    fn thin(&self, paint: Paint, pt: f64) -> Stroke {
        Stroke {
            paint,
            width: f((pt * PT_PX * self.zoom).max(0.6)),
            dash: Dash::Solid,
        }
    }

    /// A support's or a hinge's symbol, turned and put at its node.
    fn symbol(&self, name: &str, at: P, rotate: f64, paint: Paint, out: &mut Painted) {
        let t = (rotate * PI) / 180.;
        let place = |(x, y): (f64, f64)| {
            P::new(
                at.x + x * t.cos() - y * t.sin(),
                at.y + x * t.sin() + y * t.cos(),
            )
        };
        for shape in symbol(name) {
            let fill = |fill: &Option<Fill>| {
                fill.map(|fill| match fill {
                    Fill::Paper => Paint::Paper,
                    Fill::Ink => paint,
                })
            };
            match shape {
                SymbolShape::Circle { c, r, fill: inside } => {
                    let c = place(*c);
                    out.see(&[P::new(c.x - r, c.y - r), P::new(c.x + r, c.y + r)]);
                    let (c, r) = (self.at(c), f(r / self.scale));
                    out.shapes.push(Shape::Ellipse {
                        rect: Rect::new(c.x - r, c.y - r, 2. * r, 2. * r),
                        fill: fill(inside),
                        stroke: Some(self.thin(paint, 0.4)),
                    });
                }
                SymbolShape::Line {
                    points,
                    closed,
                    fill: inside,
                    heavy,
                    bare,
                } => {
                    let points: Vec<P> = points.iter().map(|p| place(*p)).collect();
                    out.see(&points);
                    let points: Vec<Pt> = points.iter().map(|p| self.at(*p)).collect();
                    let stroke = self.thin(paint, if *heavy { 0.8 } else { 0.4 });
                    out.shapes.push(if *bare {
                        Shape::Polygon {
                            points,
                            fill: Some(Paint::Paper),
                            stroke: None,
                        }
                    } else if *closed {
                        Shape::Polygon {
                            points,
                            fill: fill(inside),
                            stroke: Some(stroke),
                        }
                    } else {
                        Shape::Line {
                            points,
                            stroke,
                            heads: (false, false),
                        }
                    });
                }
            }
        }
    }

    fn item(&self, item: &Item, shift: P, out: &mut Painted) {
        match item {
            Item::Line {
                pts,
                ink,
                closed,
                arrow,
                controls,
                own,
                ..
            } => {
                let stroke = self.stroke(*ink, own);
                let moved: Vec<P> = pts.iter().map(|p| p.plus(shift)).collect();
                match controls {
                    Some([c1, c2]) if moved.len() >= 2 => {
                        let (c1, c2) = (c1.plus(shift), c2.plus(shift));
                        out.see(&cubic_points(moved[0], c1, c2, moved[1], 24));
                        out.shapes.push(Shape::Curve {
                            from: self.at(moved[0]),
                            c1: self.at(c1),
                            c2: self.at(c2),
                            to: self.at(moved[1]),
                            stroke,
                            heads: (false, false),
                        });
                    }
                    _ => {
                        out.see(&moved);
                        let points: Vec<Pt> = moved.iter().map(|p| self.at(*p)).collect();
                        out.shapes.push(if *closed {
                            Shape::Polygon {
                                points,
                                fill: None,
                                stroke: Some(stroke),
                            }
                        } else {
                            Shape::Line {
                                points,
                                stroke,
                                heads: (*arrow == Some("<->"), arrow.is_some()),
                            }
                        });
                    }
                }
            }
            Item::Arc {
                c,
                r,
                from,
                to,
                ink,
                own,
                ..
            } => {
                let c = c.plus(shift);
                let points: Vec<P> = (0..=24u32)
                    .map(|i| {
                        let a = ((from + ((to - from) * f64::from(i)) / 24.) * PI) / 180.;
                        P::new(c.x + r * a.cos(), c.y + r * a.sin())
                    })
                    .collect();
                out.see(&points);
                out.shapes.push(Shape::Line {
                    points: points.iter().map(|p| self.at(*p)).collect(),
                    stroke: self.stroke(*ink, own),
                    heads: (false, true),
                });
            }
            Item::Pic {
                name,
                at,
                rotate,
                faint,
                colour,
                ..
            } => {
                let paint = match colour {
                    Some(colour) => colour_paint(colour),
                    None if *faint => Paint::Muted,
                    None => Paint::Ink,
                };
                self.symbol(name, at.plus(shift), *rotate, paint, out);
            }
            Item::Text { label, colour, .. } => {
                let b = text_box(label).shifted(shift);
                out.see(&[P::new(b.x0, b.y0), P::new(b.x1, b.y1)]);
                out.shapes.push(Shape::Text {
                    at: self.at(P::new((b.x0 + b.x1) / 2., (b.y0 + b.y1) / 2.)),
                    text: shown(&label.tex),
                    size: f(TEXT_PT * PT_PX * self.zoom),
                    paint: colour.as_deref().map_or(Paint::Ink, colour_paint),
                    backed: false,
                });
            }
            Item::Dot { at, r, open } => {
                let c = at.plus(shift);
                out.see(&[P::new(c.x - r, c.y - r), P::new(c.x + r, c.y + r)]);
                let (c, r) = (self.at(c), f(r / self.scale));
                out.shapes.push(Shape::Ellipse {
                    rect: Rect::new(c.x - r, c.y - r, 2. * r, 2. * r),
                    fill: Some(if *open { Paint::Paper } else { Paint::Ink }),
                    stroke: Some(self.thin(Paint::Ink, 0.4)),
                });
            }
        }
    }

    fn finish(&self, id: &str, painted: Painted, line: bool) -> SceneItem {
        let corners: Vec<Pt> = painted.seen.iter().map(|p| self.at(*p)).collect();
        SceneItem {
            id: id.to_owned(),
            bounds: Rect::around(&corners).unwrap_or_default(),
            shapes: painted.shapes,
            ports: Vec::new(),
            handles: Vec::new(),
            line,
        }
    }
}

/// One selectable thing's shapes, and the points (cm) its bounds go round.
#[derive(Default)]
struct Painted {
    shapes: Vec<Shape>,
    seen: Vec<P>,
}

impl Painted {
    fn see(&mut self, points: &[P]) {
        self.seen.extend_from_slice(points);
    }

    /// Shapes no click picks: what isn't a part of the drawing (a diagram, a reaction's label).
    fn unpicked(mut self) -> Self {
        for shape in &mut self.shapes {
            let outline = match shape {
                Shape::Line { points, stroke, .. }
                | Shape::Polygon {
                    points,
                    stroke: Some(stroke),
                    ..
                } => Some((
                    points.clone(),
                    *stroke,
                    matches!(shape, Shape::Polygon { .. }),
                )),
                _ => None,
            };
            // an arrowhead is worth keeping on a reaction: only what has none becomes a path
            if let Some((points, stroke, closed)) = outline
                && !matches!(
                    shape,
                    Shape::Line {
                        heads: (_, true),
                        ..
                    }
                )
            {
                let mut segments: Vec<Seg> = points
                    .iter()
                    .enumerate()
                    .map(|(i, p)| if i == 0 { Seg::Move(*p) } else { Seg::Line(*p) })
                    .collect();
                if closed {
                    segments.push(Seg::Close);
                }
                *shape = Shape::Path {
                    segments,
                    fill: None,
                    stroke: Some(stroke),
                };
            }
        }
        self
    }
}

/// A part is picked anywhere in its bounds when it's a symbol or a note, near its lines otherwise.
fn boxed(model: &Model, id: &str) -> bool {
    model
        .parts
        .iter()
        .any(|p| p.id() == id && matches!(p, Part::Support(_) | Part::Note(_) | Part::Axes { .. }))
}

/// The handles a part alone selected shows: a bent member's sag, a cut's two ends.
fn handles(model: &Model, id: &str) -> Vec<Port> {
    let at = |p: P| Pt::new(f(p.x), f(-p.y));
    model
        .parts
        .iter()
        .find(|p| p.id() == id)
        .map_or_else(Vec::new, |part| match part {
            Part::Member(m) => bend_of(m).map_or_else(Vec::new, |bend| {
                let frame = model.frame_of(m);
                vec![Port {
                    id: "sag".into(),
                    at: at(model.point_along(m, bend_peak(bend) * frame.length, &frame)),
                }]
            }),
            Part::Cut(cut) => vec![
                Port {
                    id: "p".into(),
                    at: at(cut.p),
                },
                Port {
                    id: "q".into(),
                    at: at(cut.q),
                },
            ],
            _ => Vec::new(),
        })
}

/// What the canvas draws: the export's own scene, each part an item to pick and drag, and each
/// joint a small ring over them.
pub(super) fn scene(drawing: &Drawing) -> Scene {
    let model = Model::read(drawing.model());
    let style = read_style(drawing.style());
    let solution = solve(&model);
    let drawn = build_scene(&model, &solution, &style, true);
    let scale = fit_scale(&model, style.width);
    let painter = Painter {
        scale,
        zoom: px_per_unit(&style) / (scale * PX_PER_CM),
    };
    // parts in the order they're first drawn; what belongs to none, in runs between them
    let mut groups: Vec<(String, Painted, bool)> = Vec::new();
    for block in &drawn.blocks {
        for item in &block.items {
            let id = item
                .id()
                .filter(|id| model.parts.iter().any(|p| p.id() == *id));
            let at = match id {
                Some(id) => groups
                    .iter()
                    .position(|(have, _, part)| *part && have == id),
                None => groups.len().checked_sub(1).filter(|last| !groups[*last].2),
            };
            let at = at.unwrap_or_else(|| {
                let name = id.map_or_else(|| format!("~{}", groups.len()), str::to_owned);
                groups.push((name, Painted::default(), id.is_some()));
                groups.len() - 1
            });
            painter.item(item, block.shift(), &mut groups[at].1);
        }
    }
    let mut items: Vec<SceneItem> = groups
        .into_iter()
        .map(|(id, painted, part)| {
            if part {
                let mut item = painter.finish(&id, painted, !boxed(&model, &id));
                item.handles = handles(&model, &id);
                item
            } else {
                painter.finish(&id, painted.unpicked(), true)
            }
        })
        .collect();
    // the joints, over everything: a ring to pick and drag
    let r = 0.09 / scale;
    let reach = f(r * 1.8);
    for node in &model.nodes {
        let c = Pt::new(f(node.at.x), f(-node.at.y));
        items.push(SceneItem {
            id: node.id.clone(),
            bounds: Rect::new(c.x - reach, c.y - reach, 2. * reach, 2. * reach),
            shapes: vec![Shape::Ellipse {
                rect: Rect::new(c.x - f(r), c.y - f(r), f(2. * r), f(2. * r)),
                fill: Some(Paint::Paper),
                stroke: Some(painter.thin(Paint::Hue, 0.8)),
            }],
            ports: Vec::new(),
            handles: Vec::new(),
            line: false,
        });
    }
    Scene { items }
}
