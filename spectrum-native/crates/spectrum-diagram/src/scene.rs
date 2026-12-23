//! The canvas's side of a studio: what to draw, in grid units with y down, what the canvas sends
//! back when the drawing is clicked and dragged, and the view's arithmetic (pan, zoom, fit, the
//! counting grid). No GPUI here: `view/canvas.rs` paints it.

/// A point in grid units, y down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
}

impl Pt {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn distance(self, other: Self) -> f32 {
        (self.x - other.x).hypot(self.y - other.y)
    }
}

/// A rectangle in grid units, from its top-left corner.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// The rectangle two corners span, whichever way they were dragged.
    pub fn spanning(a: Pt, b: Pt) -> Self {
        Self::new(
            a.x.min(b.x),
            a.y.min(b.y),
            (a.x - b.x).abs(),
            (a.y - b.y).abs(),
        )
    }

    /// The smallest rectangle round these points; `None` for none.
    pub fn around(points: &[Pt]) -> Option<Self> {
        let first = points.first()?;
        let mut rect = Self::new(first.x, first.y, 0., 0.);
        for p in points {
            rect = rect.union(Self::new(p.x, p.y, 0., 0.));
        }
        Some(rect)
    }

    pub fn centre(self) -> Pt {
        Pt::new(self.x + self.w / 2., self.y + self.h / 2.)
    }

    pub fn contains(self, p: Pt) -> bool {
        p.x >= self.x && p.x <= self.x + self.w && p.y >= self.y && p.y <= self.y + self.h
    }

    /// `other` lies wholly within.
    pub fn holds(self, other: Self) -> bool {
        other.x >= self.x
            && other.y >= self.y
            && other.x + other.w <= self.x + self.w
            && other.y + other.h <= self.y + self.h
    }

    #[must_use]
    pub fn union(self, other: Self) -> Self {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        let right = (self.x + self.w).max(other.x + other.w);
        let bottom = (self.y + self.h).max(other.y + other.h);
        Self::new(x, y, right - x, bottom - y)
    }

    #[must_use]
    pub fn grown(self, by: f32) -> Self {
        Self::new(self.x - by, self.y - by, self.w + 2. * by, self.h + 2. * by)
    }
}

/// A colour by what it is for; the canvas picks the light or dark canvas's own. `Rgb` is a colour
/// the drawing itself keeps (a box's fill).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    /// The drawing's lines and text.
    Ink,
    /// Guides and what's secondary.
    Muted,
    /// The studio's hue: what's selected, highlighted.
    Hue,
    /// The canvas's own colour, to hide what's under a label.
    Paper,
    Rgb(u8, u8, u8),
}

impl Paint {
    /// `#rrggbb` as a drawing keeps a colour; `None` for anything else.
    pub fn hex(colour: &str) -> Option<Self> {
        let hex = colour.strip_prefix('#').filter(|h| h.len() == 6)?;
        let part = |at: usize| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok();
        Some(Self::Rgb(part(0)?, part(2)?, part(4)?))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dash {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

/// A line's look; `width` in pixels at 100 %.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub paint: Paint,
    pub width: f32,
    pub dash: Dash,
}

impl Stroke {
    pub const INK: Self = Self {
        paint: Paint::Ink,
        width: 1.4,
        dash: Dash::Solid,
    };
}

/// An arrowhead at a line's start and at its end.
pub type Heads = (bool, bool);

/// One stretch of a [`Shape::Path`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    Move(Pt),
    Line(Pt),
    /// A cubic Bézier from where the path is.
    Curve {
        c1: Pt,
        c2: Pt,
        to: Pt,
    },
    Close,
}

/// One thing the canvas paints.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// `radius` in grid units.
    Rect {
        rect: Rect,
        radius: f32,
        fill: Option<Paint>,
        stroke: Option<Stroke>,
    },
    Ellipse {
        rect: Rect,
        fill: Option<Paint>,
        stroke: Option<Stroke>,
    },
    Polygon {
        points: Vec<Pt>,
        fill: Option<Paint>,
        stroke: Option<Stroke>,
    },
    Line {
        points: Vec<Pt>,
        stroke: Stroke,
        heads: Heads,
    },
    /// A cubic Bézier.
    Curve {
        from: Pt,
        c1: Pt,
        c2: Pt,
        to: Pt,
        stroke: Stroke,
        heads: Heads,
    },
    /// Any outline: what TeX drew of a symbol, stretch by stretch.
    Path {
        segments: Vec<Seg>,
        fill: Option<Paint>,
        stroke: Option<Stroke>,
    },
    /// Centred on `at`, one line per `\n`; `size` in pixels at 100 %.
    Text {
        at: Pt,
        text: String,
        size: f32,
        paint: Paint,
        /// Over a patch of the canvas's colour, as a label on a line sits.
        backed: bool,
    },
}

/// A turn, flip, stretch and shift of the canvas: `x' = a·x + c·y + e`, `y' = b·x + d·y + f`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

impl Affine {
    pub const IDENTITY: Self = Self {
        a: 1.,
        b: 0.,
        c: 0.,
        d: 1.,
        e: 0.,
        f: 0.,
    };

    pub fn apply(&self, p: Pt) -> Pt {
        Pt::new(
            self.a * p.x + self.c * p.y + self.e,
            self.b * p.x + self.d * p.y + self.f,
        )
    }

    /// How much it scales lengths (a line's width, a text's size).
    pub fn scale(&self) -> f32 {
        (self.a * self.d - self.b * self.c).abs().sqrt()
    }
}

/// An ellipse as four Bézier curves.
fn ellipse_path(rect: Rect) -> Vec<Seg> {
    const K: f32 = 0.552_284_8;
    let (c, rx, ry) = (rect.centre(), rect.w / 2., rect.h / 2.);
    let at = |x: f32, y: f32| Pt::new(c.x + x * rx, c.y + y * ry);
    vec![
        Seg::Move(at(1., 0.)),
        Seg::Curve {
            c1: at(1., K),
            c2: at(K, 1.),
            to: at(0., 1.),
        },
        Seg::Curve {
            c1: at(-K, 1.),
            c2: at(-1., K),
            to: at(-1., 0.),
        },
        Seg::Curve {
            c1: at(-1., -K),
            c2: at(-K, -1.),
            to: at(0., -1.),
        },
        Seg::Curve {
            c1: at(K, -1.),
            c2: at(1., -K),
            to: at(1., 0.),
        },
        Seg::Close,
    ]
}

impl Shape {
    /// The shape turned, flipped, stretched and shifted (a symbol as its part is placed). A box or
    /// an ellipse becomes its outline, so any turn draws it; text moves and stays upright.
    #[must_use]
    pub fn transformed(&self, by: &Affine) -> Self {
        let at = |p: &Pt| by.apply(*p);
        let scaled = |stroke: &Stroke| Stroke {
            width: stroke.width * by.scale(),
            ..*stroke
        };
        let path = |segments: &[Seg]| {
            segments
                .iter()
                .map(|segment| match segment {
                    Seg::Move(p) => Seg::Move(at(p)),
                    Seg::Line(p) => Seg::Line(at(p)),
                    Seg::Curve { c1, c2, to } => Seg::Curve {
                        c1: at(c1),
                        c2: at(c2),
                        to: at(to),
                    },
                    Seg::Close => Seg::Close,
                })
                .collect()
        };
        match self {
            Self::Rect {
                rect, fill, stroke, ..
            } => Self::Polygon {
                points: [
                    Pt::new(rect.x, rect.y),
                    Pt::new(rect.x + rect.w, rect.y),
                    Pt::new(rect.x + rect.w, rect.y + rect.h),
                    Pt::new(rect.x, rect.y + rect.h),
                ]
                .iter()
                .map(at)
                .collect(),
                fill: *fill,
                stroke: stroke.as_ref().map(scaled),
            },
            Self::Ellipse { rect, fill, stroke } => Self::Path {
                segments: path(&ellipse_path(*rect)),
                fill: *fill,
                stroke: stroke.as_ref().map(scaled),
            },
            Self::Polygon {
                points,
                fill,
                stroke,
            } => Self::Polygon {
                points: points.iter().map(at).collect(),
                fill: *fill,
                stroke: stroke.as_ref().map(scaled),
            },
            Self::Line {
                points,
                stroke,
                heads,
            } => Self::Line {
                points: points.iter().map(at).collect(),
                stroke: scaled(stroke),
                heads: *heads,
            },
            Self::Curve {
                from,
                c1,
                c2,
                to,
                stroke,
                heads,
            } => Self::Curve {
                from: at(from),
                c1: at(c1),
                c2: at(c2),
                to: at(to),
                stroke: scaled(stroke),
                heads: *heads,
            },
            Self::Path {
                segments,
                fill,
                stroke,
            } => Self::Path {
                segments: path(segments),
                fill: *fill,
                stroke: stroke.as_ref().map(scaled),
            },
            Self::Text {
                at: centre,
                text,
                size,
                paint,
                backed,
            } => Self::Text {
                at: at(centre),
                text: text.clone(),
                size: size * by.scale(),
                paint: *paint,
                backed: *backed,
            },
        }
    }

    /// The points a click near the shape is measured against, for an item that is a line.
    fn spine(&self) -> Vec<Pt> {
        match self {
            Self::Line { points, .. } | Self::Polygon { points, .. } => points.clone(),
            Self::Curve {
                from, c1, c2, to, ..
            } => (0..=16u8)
                .map(|i| {
                    let t = f32::from(i) / 16.;
                    let u = 1. - t;
                    let at = |a: f32, b: f32, c: f32, d: f32| {
                        u * u * u * a + 3. * u * u * t * b + 3. * u * t * t * c + t * t * t * d
                    };
                    Pt::new(at(from.x, c1.x, c2.x, to.x), at(from.y, c1.y, c2.y, to.y))
                })
                .collect(),
            _ => Vec::new(),
        }
    }
}

/// Where a Connect tool's line may start or end on an item.
#[derive(Clone, Debug, PartialEq)]
pub struct Port {
    pub id: String,
    pub at: Pt,
}

/// One selectable thing: a box, a part, a wire, an arrow.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// The id gestures, the selection and the inspector name it by.
    pub id: String,
    pub bounds: Rect,
    pub shapes: Vec<Shape>,
    pub ports: Vec<Port>,
    /// Shown while it alone is selected: a drag of one is a [`Gesture::Reshape`] (a wire's
    /// points, a part's two ends, a box's corners).
    pub handles: Vec<Port>,
    /// Picked by a click near its lines rather than anywhere in its bounds (an arrow, a wire), and
    /// not dragged by itself.
    pub line: bool,
}

impl Item {
    /// The outline of an item that is a frame: a closed shape with nothing filled, so what is
    /// behind it shows.
    fn frame(&self) -> Option<Rect> {
        let filled = |shape: &Shape| {
            matches!(
                shape,
                Shape::Rect { fill: Some(_), .. }
                    | Shape::Ellipse { fill: Some(_), .. }
                    | Shape::Polygon { fill: Some(_), .. }
                    | Shape::Path { fill: Some(_), .. }
            )
        };
        if self.line || self.shapes.iter().any(filled) {
            return None;
        }
        self.shapes.iter().find_map(|shape| match shape {
            Shape::Rect { rect, .. } | Shape::Ellipse { rect, .. } => Some(*rect),
            Shape::Polygon { points, .. } => Rect::around(points),
            _ => None,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    /// In drawing order: later items are over earlier ones.
    pub items: Vec<Item>,
}

fn distance_to_segment(p: Pt, a: Pt, b: Pt) -> f32 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length = dx * dx + dy * dy;
    let t = if length == 0. {
        0.
    } else {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / length).clamp(0., 1.)
    };
    p.distance(Pt::new(a.x + t * dx, a.y + t * dy))
}

impl Scene {
    pub fn item(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }

    /// Everything's bounds; `None` for an empty drawing.
    pub fn bounds(&self) -> Option<Rect> {
        self.items.iter().map(|i| i.bounds).reduce(Rect::union)
    }

    /// The topmost item at `p`: a box anywhere in its bounds, a line within `reach` grid units.
    /// Inside an unfilled frame, what it goes round comes first.
    pub fn hit(&self, p: Pt, reach: f32) -> Option<&Item> {
        let mut under = self.hits(p, reach);
        let mut found = under.next()?;
        for item in under {
            let Some(inside) = found.frame() else { break };
            if !inside.grown(-reach).contains(p) {
                break;
            }
            if found.bounds.holds(item.bounds) {
                found = item;
            }
        }
        Some(found)
    }

    fn hits(&self, p: Pt, reach: f32) -> impl Iterator<Item = &Item> {
        self.items.iter().rev().filter(move |item| {
            if !item.line {
                return item.bounds.contains(p);
            }
            item.bounds.grown(reach).contains(p)
                && item.shapes.iter().any(|shape| {
                    shape
                        .spine()
                        .windows(2)
                        .any(|ends| distance_to_segment(p, ends[0], ends[1]) <= reach)
                })
        })
    }

    /// The items a marquee goes round: boxes wholly inside it, and lines whose ends both are.
    pub fn inside(&self, marquee: Rect) -> Vec<String> {
        self.items
            .iter()
            .filter(|i| marquee.holds(i.bounds))
            .map(|i| i.id.clone())
            .collect()
    }
}

/// What the canvas reports of a click or a drag, for the studio to change its model by.
#[derive(Clone, Debug, PartialEq)]
pub enum Gesture {
    /// A click on the canvas with a placing tool (or a part dropped), snapped.
    Place { tool: String, at: Pt },
    /// The selection dragged by this much, snapped.
    Move { ids: Vec<String>, dx: f32, dy: f32 },
    /// A Connect tool's drag from one item to another (or back to itself); a port when the drag
    /// started or ended on one.
    Connect {
        from: String,
        to: String,
        from_port: Option<String>,
        to_port: Option<String>,
    },
    /// A drawing tool's points, snapped: the two ends of a drag (a wire, a part between two
    /// points, a box's corners), or every point clicked with a point-by-point tool (a polygon),
    /// finished with a double-click or Return. A click without a drag is a [`Gesture::Place`].
    Draw { tool: String, points: Vec<Pt> },
    /// A selected item's handle dragged to a point, snapped.
    Reshape { id: String, handle: String, to: Pt },
}

/// A studio's grid: sizes in grid units, `unit` in pixels at 100 %.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridSpec {
    /// Pixels per grid unit at 100 %.
    pub unit: f32,
    /// What positions snap to.
    pub snap: f32,
    /// Between two dots.
    pub dots: f32,
    /// The studio's own interval between the larger marks (a centimetre, a metre), in place of
    /// Settings' "every N".
    pub major: Option<f32>,
    /// Darker lines through (0, 0), for a canvas with axes.
    pub origin: bool,
}

impl Default for GridSpec {
    fn default() -> Self {
        Self {
            unit: 10.,
            snap: 1.,
            dots: 2.,
            major: None,
            origin: false,
        }
    }
}

impl GridSpec {
    pub fn snapped(&self, p: Pt) -> Pt {
        let to = |v: f32| (v / self.snap).round() * self.snap;
        Pt::new(to(p.x), to(p.y))
    }
}

pub const MIN_ZOOM: f32 = 0.2;
pub const MAX_ZOOM: f32 = 4.;
/// A drawing opened is fitted to the window, no closer than this.
const FIT_MAX_ZOOM: f32 = 1.5;
const FIT_PADDING: f32 = 0.3;

/// The canvas's view: where grid (0, 0) is in the pane, in pixels, and the zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub pan: (f32, f32),
    pub zoom: f32,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            pan: (0., 0.),
            zoom: 1.,
        }
    }
}

impl Viewport {
    /// Pixels per grid unit now.
    pub fn scale(&self, grid: &GridSpec) -> f32 {
        grid.unit * self.zoom
    }

    pub fn to_screen(&self, grid: &GridSpec, p: Pt) -> (f32, f32) {
        let s = self.scale(grid);
        (self.pan.0 + p.x * s, self.pan.1 + p.y * s)
    }

    pub fn to_grid(&self, grid: &GridSpec, at: (f32, f32)) -> Pt {
        let s = self.scale(grid);
        Pt::new((at.0 - self.pan.0) / s, (at.1 - self.pan.1) / s)
    }

    /// Zooms by `factor` keeping what's under `at` (pane pixels) where it is.
    pub fn zoom_about(&mut self, at: (f32, f32), factor: f32) {
        let zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let by = zoom / self.zoom;
        self.pan = (
            at.0 - (at.0 - self.pan.0) * by,
            at.1 - (at.1 - self.pan.1) * by,
        );
        self.zoom = zoom;
    }

    /// The whole drawing in a pane of `size` pixels, with room round it; an empty one at 100 %,
    /// its (0, 0) a little in from the corner.
    pub fn fit(grid: &GridSpec, bounds: Option<Rect>, size: (f32, f32)) -> Self {
        let Some(bounds) = bounds.filter(|b| size.0 > 0. && size.1 > 0. && (b.w > 0. || b.h > 0.))
        else {
            return Self {
                pan: (size.0 * 0.25, size.1 * 0.25),
                zoom: 1.,
            };
        };
        let room = 1. + 2. * FIT_PADDING;
        let zoom = (size.0 / (bounds.w.max(1.) * grid.unit * room))
            .min(size.1 / (bounds.h.max(1.) * grid.unit * room))
            .clamp(MIN_ZOOM, FIT_MAX_ZOOM);
        let centre = bounds.centre();
        let s = grid.unit * zoom;
        Self {
            pan: (size.0 / 2. - centre.x * s, size.1 / 2. - centre.y * s),
            zoom,
        }
    }
}

/// The closest two dots are drawn, and two larger marks, in pixels: under these the grid thins out.
const MIN_MINOR: f32 = 8.;
const MIN_MAJOR: f32 = 24.;

/// How far apart the grid's dots (minor) and its larger marks (major) are drawn, in screen pixels
/// (2.8's `gridSpacing`). `step`: one dot step on screen now; `every`: Settings' "every N".
///
/// Without `major`, the marks fall every `every` dots, and zoomed out every 2nd, 4th, 8th… step
/// has a dot, so they stay 8 px apart. With `major` (the screen size of the
/// studio's own interval: a metre, a centimetre), the marks keep to that interval whatever `every`
/// says. Zoomed out, they go to every 2nd, 5th, 10th… interval so they stay 24 px apart, and the
/// dots to the fewest steps that are 8 px apart and still land on every mark.
pub fn grid_spacing(step: f32, every: u32, major: Option<f32>) -> (f32, f32) {
    #[allow(clippy::cast_precision_loss, reason = "2 to 20")]
    let every = every as f32;
    let Some(major) = major.filter(|m| *m > 0. && step > 0.) else {
        let mut minor = step;
        while minor > 0. && minor < MIN_MINOR {
            minor *= 2.;
        }
        return (minor, minor * every);
    };
    // 1, 2, 5, 10, 20, 50…
    let mut reach = 1.;
    let mut i = 0i32;
    while major * reach < MIN_MAJOR {
        reach = [1., 2., 5.][i.rem_euclid(3) as usize] * 10f32.powi(i / 3);
        i += 1;
    }
    let far = major * reach;
    let steps = (far / step).round();
    if (steps * step - far).abs() > 1e-4 * far {
        return (if step >= MIN_MINOR { step } else { far }, far);
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a small positive count"
    )]
    let count = steps.max(1.) as u32;
    for n in 1..=count {
        #[allow(clippy::cast_precision_loss, reason = "a small count")]
        let minor = n as f32 * step;
        if count.is_multiple_of(n) && minor >= MIN_MINOR {
            return (minor, far);
        }
    }
    (far, far)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxed(id: &str, rect: Rect) -> Item {
        Item {
            id: id.into(),
            bounds: rect,
            shapes: Vec::new(),
            ports: Vec::new(),
            handles: Vec::new(),
            line: false,
        }
    }

    #[test]
    fn a_click_inside_an_unfilled_frame_picks_what_it_goes_round() {
        let frame = |id: &str, rect: Rect, fill: Option<Paint>| Item {
            shapes: vec![Shape::Rect {
                rect,
                radius: 0.,
                fill,
                stroke: Some(Stroke::INK),
            }],
            ..boxed(id, rect.grown(0.3))
        };
        let part = || boxed("r1", Rect::new(4., 4., 2., 2.));
        let hit = |items: Vec<Item>, x, y| {
            let scene = Scene { items };
            scene.hit(Pt::new(x, y), 0.4).map(|i| i.id.clone()).unwrap()
        };
        let all = |fill| {
            let inner = frame("inner", Rect::new(2., 2., 6., 6.), fill);
            vec![
                part(),
                inner,
                frame("outer", Rect::new(0., 0., 10., 10.), fill),
            ]
        };
        assert_eq!(hit(all(None), 5., 5.), "r1");
        assert_eq!(hit(all(None), 3., 3.), "inner");
        // its own line, and where there is nothing in it
        assert_eq!(hit(all(None), 0.1, 5.), "outer");
        assert_eq!(hit(all(None), 1., 5.), "outer");
        assert_eq!(hit(all(Some(Paint::Paper)), 5., 5.), "outer");
    }

    #[test]
    fn a_click_picks_the_topmost_box_and_lines_only_near_them() {
        let line = Item {
            id: "e1".into(),
            bounds: Rect::new(0., 0., 10., 10.),
            shapes: vec![Shape::Line {
                points: vec![Pt::new(0., 0.), Pt::new(10., 10.)],
                stroke: Stroke::INK,
                heads: (false, true),
            }],
            ports: Vec::new(),
            handles: Vec::new(),
            line: true,
        };
        let scene = Scene {
            items: vec![
                boxed("n1", Rect::new(0., 0., 8., 4.)),
                boxed("n2", Rect::new(4., 2., 8., 4.)),
                line,
            ],
        };
        assert_eq!(
            scene.hit(Pt::new(5., 3.), 0.4).map(|i| i.id.as_str()),
            Some("n2")
        );
        assert_eq!(
            scene.hit(Pt::new(1., 3.), 0.4).map(|i| i.id.as_str()),
            Some("n1")
        );
        assert_eq!(
            scene.hit(Pt::new(9., 9.2), 0.4).map(|i| i.id.as_str()),
            Some("e1")
        );
        assert_eq!(
            scene.hit(Pt::new(2., 9.), 0.4),
            None,
            "in the arrow's bounds, far from it"
        );
        assert_eq!(scene.inside(Rect::new(-1., -1., 10., 6.)), ["n1"]);
        assert_eq!(scene.bounds(), Some(Rect::new(0., 0., 12., 10.)));
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer() {
        let grid = GridSpec::default();
        let mut view = Viewport {
            pan: (40., 20.),
            zoom: 1.,
        };
        let under = view.to_grid(&grid, (200., 120.));
        view.zoom_about((200., 120.), 1.5);
        let after = view.to_screen(&grid, under);
        assert!((after.0 - 200.).abs() < 0.01 && (after.1 - 120.).abs() < 0.01);
        view.zoom_about((0., 0.), 100.);
        assert!((view.zoom - MAX_ZOOM).abs() < f32::EPSILON);
    }

    #[test]
    fn fitting_centres_the_drawing_and_an_empty_one_starts_at_full_size() {
        let grid = GridSpec::default();
        let view = Viewport::fit(&grid, Some(Rect::new(0., 0., 20., 10.)), (800., 400.));
        let centre = view.to_screen(&grid, Pt::new(10., 5.));
        assert!((centre.0 - 400.).abs() < 0.01 && (centre.1 - 200.).abs() < 0.01);
        assert!(view.zoom <= 1.5);
        assert!((Viewport::fit(&grid, None, (800., 400.)).zoom - 1.).abs() < f32::EPSILON);
    }

    #[test]
    fn the_grid_thins_as_it_zooms_out() {
        // no interval of the studio's own: Settings' every N, nothing thinned
        assert_eq!(grid_spacing(20., 5, None), (20., 100.));
        assert_eq!(grid_spacing(3., 5, None), (12., 60.));
        // a centimetre of 40 px in steps of 10 px: every step is far enough apart
        assert_eq!(grid_spacing(10., 5, Some(40.)), (10., 40.));
        // zoomed out to 4 px a step: marks at every second centimetre, dots at 8 px
        assert_eq!(grid_spacing(4., 5, Some(16.)), (8., 32.));
        // an interval that isn't a whole number of steps: dots stay on the steps
        assert_eq!(grid_spacing(9., 5, Some(40.)), (9., 40.));
    }

    #[test]
    fn a_drawings_own_colours_read_from_hex() {
        assert_eq!(Paint::hex("#ffcc00"), Some(Paint::Rgb(255, 204, 0)));
        assert_eq!(Paint::hex("blue!15"), None);
    }
}
