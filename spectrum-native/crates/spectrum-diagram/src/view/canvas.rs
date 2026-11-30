//! The one canvas every studio draws on (Blueprint 9's dot-grid workspace): the counting grid, the
//! studio's scene, what's selected with its ports, a marquee or a line being connected, and the
//! minimap. Painted fresh each frame from a snapshot; `actions.rs` turns the mouse into gestures.

use crate::scene::{
    Dash, GridSpec, Paint, Pt, Rect, Scene, Seg, Shape, Stroke, Viewport, grid_spacing,
};
use gpui_kit::{
    App, BorderStyle, Bounds, Hsla, PathBuilder, Pixels, Point, Rgba, SharedString, TextAlign,
    TextRun, Window, fill, point, px, quad, size,
};
use spectrum_core::settings::ComposerGrid;
use spectrum_theme::{ColourStyle, SpectrumTheme, ThemeMode, ToolbarSlot};

/// The canvas's own colours: the light or the dark canvas's, whichever the app's theme is.
#[derive(Clone, Copy)]
pub(crate) struct CanvasColours {
    pub paper: Hsla,
    pub ink: Hsla,
    pub muted: Hsla,
    pub hue: Hsla,
    pub grid: Hsla,
    pub line: Hsla,
}

impl CanvasColours {
    /// `dark`: Settings › Diagram composer's dark canvas, whatever the window's theme.
    pub fn new(theme: &SpectrumTheme, dark: bool, slot: ToolbarSlot, cx: &App) -> Self {
        let own;
        let theme = if dark == theme.is_dark() {
            theme
        } else {
            let mode = if dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            };
            own = SpectrumTheme::new(mode, ColourStyle::Spectrum, cx.window_appearance());
            &own
        };
        Self {
            paper: theme.bg_panel,
            ink: theme.text,
            muted: theme.text_tertiary,
            hue: theme.toolbar(slot).fg,
            grid: theme.border_strong,
            line: theme.border,
        }
    }

    fn paint(&self, paint: Paint) -> Hsla {
        match paint {
            Paint::Ink => self.ink,
            Paint::Muted => self.muted,
            Paint::Hue => self.hue,
            Paint::Paper => self.paper,
            Paint::Rgb(r, g, b) => Rgba {
                r: f32::from(r) / 255.,
                g: f32::from(g) / 255.,
                b: f32::from(b) / 255.,
                a: 1.,
            }
            .into(),
        }
    }
}

/// What a frame draws besides the scene.
#[derive(Clone, Default)]
pub(crate) struct Overlay {
    pub selection: Vec<String>,
    pub marquee: Option<Rect>,
    /// A line being drawn from an item to the pointer.
    pub connecting: Option<(Pt, Pt)>,
    /// A point-by-point tool's line so far, to the pointer.
    pub tracing: Vec<Pt>,
    pub minimap: bool,
}

/// Everything one frame of the canvas needs.
#[derive(Clone)]
pub(crate) struct CanvasPaint {
    pub scene: Scene,
    pub grid: GridSpec,
    pub view: Viewport,
    pub kind: ComposerGrid,
    pub every: u32,
    pub colours: CanvasColours,
    pub overlay: Overlay,
}

fn alpha(colour: Hsla, a: f32) -> Hsla {
    Hsla { a, ..colour }
}

struct Frame<'a> {
    origin: Point<Pixels>,
    paint: &'a CanvasPaint,
}

impl Frame<'_> {
    fn at(&self, p: Pt) -> Point<Pixels> {
        let (x, y) = self.paint.view.to_screen(&self.paint.grid, p);
        self.origin + point(px(x), px(y))
    }

    fn bounds(&self, rect: Rect) -> Bounds<Pixels> {
        let s = self.paint.view.scale(&self.paint.grid);
        Bounds::new(
            self.at(Pt::new(rect.x, rect.y)),
            size(px(rect.w * s), px(rect.h * s)),
        )
    }

    fn zoom(&self) -> f32 {
        self.paint.view.zoom
    }
}

fn dashes(dash: Dash, width: f32) -> Option<[Pixels; 2]> {
    match dash {
        Dash::Solid => None,
        Dash::Dashed => Some([px(width * 4.), px(width * 3.)]),
        Dash::Dotted => Some([px(width), px(width * 2.5)]),
    }
}

fn stroke_path(stroke: Stroke, zoom: f32) -> PathBuilder {
    let width = (stroke.width * zoom.sqrt()).max(0.75);
    let path = PathBuilder::stroke(px(width));
    match dashes(stroke.dash, width) {
        Some(pattern) => path.dash_array(&pattern),
        None => path,
    }
}

fn trace(path: &mut PathBuilder, points: &[Point<Pixels>], closed: bool) {
    let Some((first, rest)) = points.split_first() else {
        return;
    };
    path.move_to(*first);
    for p in rest {
        path.line_to(*p);
    }
    if closed {
        path.close();
    }
}

/// A closed outline, filled and stroked.
fn paint_outline(
    points: &[Point<Pixels>],
    fill_with: Option<Hsla>,
    stroke: Option<(Stroke, Hsla)>,
    zoom: f32,
    window: &mut Window,
) {
    if let Some(colour) = fill_with {
        let mut path = PathBuilder::fill();
        trace(&mut path, points, true);
        if let Ok(path) = path.build() {
            window.paint_path(path, colour);
        }
    }
    if let Some((stroke, colour)) = stroke {
        let mut path = stroke_path(stroke, zoom);
        trace(&mut path, points, true);
        if let Ok(path) = path.build() {
            window.paint_path(path, colour);
        }
    }
}

/// An ellipse in `bounds` as four cubic curves, traced into `path`.
fn ellipse_points(bounds: Bounds<Pixels>) -> Vec<Point<Pixels>> {
    let (cx, cy) = (
        bounds.origin.x + bounds.size.width / 2.,
        bounds.origin.y + bounds.size.height / 2.,
    );
    let (rx, ry) = (bounds.size.width / 2., bounds.size.height / 2.);
    (0..48u8)
        .map(|i| {
            let t = f32::from(i) / 48. * std::f32::consts::TAU;
            point(cx + rx * t.cos(), cy + ry * t.sin())
        })
        .collect()
}

/// A rounded rectangle's outline.
fn rounded_points(bounds: Bounds<Pixels>, radius: Pixels) -> Vec<Point<Pixels>> {
    let radius = radius
        .min(bounds.size.width / 2.)
        .min(bounds.size.height / 2.);
    let (l, t) = (bounds.origin.x, bounds.origin.y);
    let (rt, b) = (l + bounds.size.width, t + bounds.size.height);
    if radius <= px(0.5) {
        return vec![point(l, t), point(rt, t), point(rt, b), point(l, b)];
    }
    let corner = |cx: Pixels, cy: Pixels, from: f32| {
        (0..=6u8).map(move |i| {
            let angle = (from + f32::from(i) * 15.).to_radians();
            point(cx + radius * angle.cos(), cy + radius * angle.sin())
        })
    };
    corner(rt - radius, t + radius, 270.)
        .chain(corner(rt - radius, b - radius, 0.))
        .chain(corner(l + radius, b - radius, 90.))
        .chain(corner(l + radius, t + radius, 180.))
        .collect()
}

/// A filled arrowhead with its tip at `tip`, pointing away from `from`.
fn paint_head(
    tip: Point<Pixels>,
    from: Point<Pixels>,
    colour: Hsla,
    zoom: f32,
    window: &mut Window,
) {
    let (dx, dy) = (f32::from(tip.x - from.x), f32::from(tip.y - from.y));
    let length = dx.hypot(dy);
    if length < 0.01 {
        return;
    }
    let (ux, uy) = (dx / length, dy / length);
    let (long, wide) = (7. * zoom.sqrt(), 2.8 * zoom.sqrt());
    let back = point(tip.x - px(ux * long), tip.y - px(uy * long));
    let points = [
        tip,
        point(back.x + px(-uy * wide), back.y + px(ux * wide)),
        point(back.x - px(-uy * wide), back.y - px(ux * wide)),
    ];
    let mut path = PathBuilder::fill();
    trace(&mut path, &points, true);
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "one label's place, look and frame"
)]
fn paint_text(
    centre: Point<Pixels>,
    text: &str,
    size_px: f32,
    colour: Hsla,
    backing: Option<Hsla>,
    window: &mut Window,
    cx: &mut App,
) {
    let font_size = px(size_px.max(5.));
    let line_height = font_size * 1.3;
    let font = window.text_style().font();
    let lines: Vec<_> = text
        .split('\n')
        .map(|line| {
            let line: SharedString = line.trim().to_owned().into();
            let run = TextRun {
                len: line.len(),
                font: font.clone(),
                color: colour,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window
                .text_system()
                .shape_line(line, font_size, &[run], None)
        })
        .collect();
    #[allow(clippy::cast_precision_loss, reason = "a handful of lines")]
    let height = line_height * lines.len() as f32;
    let width = lines
        .iter()
        .map(gpui_kit::ShapedLine::width)
        .fold(px(0.), Pixels::max);
    if let Some(paper) = backing {
        let pad = px(2.);
        window.paint_quad(fill(
            Bounds::new(
                point(centre.x - width / 2. - pad, centre.y - height / 2.),
                size(width + pad * 2., height),
            ),
            paper,
        ));
    }
    let mut y = centre.y - height / 2.;
    for line in lines {
        let _ = line.paint(
            point(centre.x - line.width() / 2., y),
            line_height,
            TextAlign::Left,
            None,
            window,
            cx,
        );
        y += line_height;
    }
}

/// Any outline, stretch by stretch: filled, then stroked.
fn paint_segments(
    frame: &Frame,
    segments: &[Seg],
    fill: Option<Paint>,
    stroke: Option<Stroke>,
    window: &mut Window,
) {
    let colours = frame.paint.colours;
    let traced = |mut path: PathBuilder| {
        for segment in segments {
            match *segment {
                Seg::Move(p) => path.move_to(frame.at(p)),
                Seg::Line(p) => path.line_to(frame.at(p)),
                Seg::Curve { c1, c2, to } => {
                    path.cubic_bezier_to(frame.at(to), frame.at(c1), frame.at(c2));
                }
                Seg::Close => path.close(),
            }
        }
        path.build()
    };
    if let Some(fill) = fill
        && let Ok(path) = traced(PathBuilder::fill())
    {
        window.paint_path(path, colours.paint(fill));
    }
    if let Some(stroke) = stroke
        && let Ok(path) = traced(stroke_path(stroke, frame.zoom()))
    {
        window.paint_path(path, colours.paint(stroke.paint));
    }
}

fn paint_shape(frame: &Frame, shape: &Shape, window: &mut Window, cx: &mut App) {
    let colours = &frame.paint.colours;
    let zoom = frame.zoom();
    let look = |stroke: &Option<Stroke>| stroke.map(|s| (s, colours.paint(s.paint)));
    match shape {
        Shape::Rect {
            rect,
            radius,
            fill,
            stroke,
        } => {
            let s = frame.paint.view.scale(&frame.paint.grid);
            let points = rounded_points(frame.bounds(*rect), px(radius * s));
            paint_outline(
                &points,
                fill.map(|f| colours.paint(f)),
                look(stroke),
                zoom,
                window,
            );
        }
        Shape::Ellipse { rect, fill, stroke } => {
            let points = ellipse_points(frame.bounds(*rect));
            paint_outline(
                &points,
                fill.map(|f| colours.paint(f)),
                look(stroke),
                zoom,
                window,
            );
        }
        Shape::Polygon {
            points,
            fill,
            stroke,
        } => {
            let points: Vec<_> = points.iter().map(|p| frame.at(*p)).collect();
            paint_outline(
                &points,
                fill.map(|f| colours.paint(f)),
                look(stroke),
                zoom,
                window,
            );
        }
        Shape::Line {
            points,
            stroke,
            heads,
        } => {
            let points: Vec<_> = points.iter().map(|p| frame.at(*p)).collect();
            let colour = colours.paint(stroke.paint);
            let mut path = stroke_path(*stroke, zoom);
            trace(&mut path, &points, false);
            if let Ok(path) = path.build() {
                window.paint_path(path, colour);
            }
            if let [first, second, ..] = points[..] {
                if heads.0 {
                    paint_head(first, second, colour, zoom, window);
                }
                if heads.1 {
                    paint_head(
                        points[points.len() - 1],
                        points[points.len() - 2],
                        colour,
                        zoom,
                        window,
                    );
                }
            }
        }
        Shape::Curve {
            from,
            c1,
            c2,
            to,
            stroke,
            heads,
        } => {
            let [a, b, c, d] = [*from, *c1, *c2, *to].map(|p| frame.at(p));
            let colour = colours.paint(stroke.paint);
            let mut path = stroke_path(*stroke, zoom);
            path.move_to(a);
            path.cubic_bezier_to(d, b, c);
            if let Ok(path) = path.build() {
                window.paint_path(path, colour);
            }
            if heads.0 {
                paint_head(a, b, colour, zoom, window);
            }
            if heads.1 {
                paint_head(d, c, colour, zoom, window);
            }
        }
        Shape::Path {
            segments,
            fill,
            stroke,
        } => paint_segments(frame, segments, *fill, *stroke, window),
        Shape::Text {
            at,
            text,
            size,
            paint,
            backed,
        } => paint_text(
            frame.at(*at),
            text,
            size * zoom,
            colours.paint(*paint),
            backed.then_some(colours.paper),
            window,
            cx,
        ),
    }
}

/// The counting grid: Settings' four backgrounds (dots with a larger dot every few, dots with a
/// line every few, grid lines with a heavier line every few, dots only).
fn paint_grid(bounds: Bounds<Pixels>, paint: &CanvasPaint, window: &mut Window) {
    let step = paint.grid.dots * paint.view.scale(&paint.grid);
    let major = paint.grid.major.map(|m| m * paint.view.scale(&paint.grid));
    let (minor, far) = grid_spacing(step, paint.every, major);
    if minor < 2. {
        return;
    }
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    // the marks repeat from the drawing's (0, 0), so they stay on the same grid points
    let first = |pan: f32, gap: f32| pan.rem_euclid(gap);
    let marks = |pan: f32, gap: f32, extent: f32| {
        let mut at = first(pan, gap);
        std::iter::from_fn(move || {
            (at <= extent).then(|| {
                let here = at;
                at += gap;
                here
            })
        })
    };
    let dot = |x: f32, y: f32, radius: f32, colour: Hsla, window: &mut Window| {
        let at = bounds.origin + point(px(x - radius), px(y - radius));
        window.paint_quad(quad(
            Bounds::new(at, size(px(radius * 2.), px(radius * 2.))),
            px(radius),
            colour,
            px(0.),
            colour,
            BorderStyle::default(),
        ));
    };
    let lines = |gap: f32, colour: Hsla, window: &mut Window| {
        for x in marks(paint.view.pan.0, gap, w) {
            let at = bounds.origin + point(px(x), px(0.));
            window.paint_quad(fill(
                Bounds::new(at, size(px(1.), bounds.size.height)),
                colour,
            ));
        }
        for y in marks(paint.view.pan.1, gap, h) {
            let at = bounds.origin + point(px(0.), px(y));
            window.paint_quad(fill(
                Bounds::new(at, size(bounds.size.width, px(1.))),
                colour,
            ));
        }
    };
    let colours = &paint.colours;
    if paint.kind == ComposerGrid::Lines {
        lines(minor, alpha(colours.grid, 0.45), window);
    } else {
        for x in marks(paint.view.pan.0, minor, w) {
            for y in marks(paint.view.pan.1, minor, h) {
                dot(x, y, 0.75, colours.grid, window);
            }
        }
    }
    match paint.kind {
        ComposerGrid::Dots => {}
        ComposerGrid::MajorDots => {
            for x in marks(paint.view.pan.0, far, w) {
                for y in marks(paint.view.pan.1, far, h) {
                    dot(x, y, 1.6, colours.grid, window);
                }
            }
        }
        ComposerGrid::MajorLines | ComposerGrid::Lines => lines(far, colours.grid, window),
    }
    if paint.grid.origin {
        let (x, y) = paint.view.pan;
        window.paint_quad(fill(
            Bounds::new(
                bounds.origin + point(px(x), px(0.)),
                size(px(1.), bounds.size.height),
            ),
            colours.muted,
        ));
        window.paint_quad(fill(
            Bounds::new(
                bounds.origin + point(px(0.), px(y)),
                size(bounds.size.width, px(1.)),
            ),
            colours.muted,
        ));
    }
}

fn dashed_box(bounds: Bounds<Pixels>, colour: Hsla, window: &mut Window) {
    window.paint_quad(quad(
        bounds,
        px(4.),
        alpha(colour, 0.08),
        px(1.),
        colour,
        BorderStyle::Dashed,
    ));
}

/// What's selected: a dashed box in the studio's hue round each item, and its ports as dots.
fn paint_selection(frame: &Frame, window: &mut Window) {
    let hue = frame.paint.colours.hue;
    for id in &frame.paint.overlay.selection {
        let Some(item) = frame.paint.scene.item(id) else {
            continue;
        };
        let bounds = frame.bounds(item.bounds);
        let grown = Bounds::new(
            bounds.origin - point(px(4.), px(4.)),
            size(bounds.size.width + px(8.), bounds.size.height + px(8.)),
        );
        dashed_box(grown, hue, window);
        // its handles when it alone is selected, else its ports
        let alone = frame.paint.overlay.selection.len() == 1 && !item.handles.is_empty();
        for port in if alone { &item.handles } else { &item.ports } {
            let at = frame.at(port.at);
            window.paint_quad(quad(
                Bounds::new(at - point(px(3.), px(3.)), size(px(6.), px(6.))),
                px(3.),
                hue,
                px(0.),
                hue,
                BorderStyle::default(),
            ));
        }
    }
}

const MINIMAP: (f32, f32) = (148., 96.);

/// A small map of the whole drawing in the corner, with the part in view outlined.
fn paint_minimap(bounds: Bounds<Pixels>, paint: &CanvasPaint, window: &mut Window) {
    let colours = &paint.colours;
    let map = Bounds::new(
        point(
            bounds.origin.x + px(10.),
            bounds.origin.y + bounds.size.height - px(MINIMAP.1 + 10.),
        ),
        size(px(MINIMAP.0), px(MINIMAP.1)),
    );
    window.paint_quad(quad(
        map,
        px(8.),
        colours.paper,
        px(1.),
        colours.line,
        BorderStyle::default(),
    ));
    // the drawing and the view together, fitted to the map
    let scale = paint.view.scale(&paint.grid);
    let seen = Rect::new(
        -paint.view.pan.0 / scale,
        -paint.view.pan.1 / scale,
        f32::from(bounds.size.width) / scale,
        f32::from(bounds.size.height) / scale,
    );
    let all = paint.scene.bounds().map_or(seen, |b| b.union(seen));
    let fit = ((MINIMAP.0 - 12.) / all.w.max(1.)).min((MINIMAP.1 - 12.) / all.h.max(1.));
    let place = |r: Rect| {
        Bounds::new(
            map.origin + point(px(6. + (r.x - all.x) * fit), px(6. + (r.y - all.y) * fit)),
            size(px((r.w * fit).max(1.5)), px((r.h * fit).max(1.5))),
        )
    };
    for item in &paint.scene.items {
        let colour = if item.line {
            colours.muted
        } else {
            alpha(colours.ink, 0.55)
        };
        window.paint_quad(fill(place(item.bounds), alpha(colour, 0.5)));
    }
    window.paint_quad(quad(
        place(seen),
        px(2.),
        alpha(colours.hue, 0.1),
        px(1.),
        colours.hue,
        BorderStyle::default(),
    ));
}

/// Paints one frame of the canvas into `bounds`.
pub(crate) fn paint_canvas(
    bounds: Bounds<Pixels>,
    paint: &CanvasPaint,
    window: &mut Window,
    cx: &mut App,
) {
    window.paint_quad(fill(bounds, paint.colours.paper));
    paint_grid(bounds, paint, window);
    let frame = Frame {
        origin: bounds.origin,
        paint,
    };
    for item in &paint.scene.items {
        for shape in &item.shapes {
            paint_shape(&frame, shape, window, cx);
        }
    }
    paint_selection(&frame, window);
    if let Some(marquee) = paint.overlay.marquee {
        dashed_box(frame.bounds(marquee), paint.colours.hue, window);
    }
    if let Some((from, to)) = paint.overlay.connecting {
        let stroke = Stroke {
            paint: Paint::Hue,
            width: 1.6,
            dash: Dash::Dashed,
        };
        let mut path = stroke_path(stroke, 1.);
        trace(&mut path, &[frame.at(from), frame.at(to)], false);
        if let Ok(path) = path.build() {
            window.paint_path(path, paint.colours.hue);
        }
    }
    if paint.overlay.tracing.len() > 1 {
        let stroke = Stroke {
            paint: Paint::Hue,
            width: 1.6,
            dash: Dash::Dashed,
        };
        let points: Vec<_> = paint.overlay.tracing.iter().map(|p| frame.at(*p)).collect();
        let mut path = stroke_path(stroke, 1.);
        trace(&mut path, &points, false);
        if let Ok(path) = path.build() {
            window.paint_path(path, paint.colours.hue);
        }
    }
    if paint.overlay.minimap {
        paint_minimap(bounds, paint, window);
    }
}

/// A palette part's small drawing: its shapes, drawn in a 40 × 16 box, fitted into `bounds`.
pub(crate) fn paint_glyph(
    bounds: Bounds<Pixels>,
    shapes: &[Shape],
    colours: CanvasColours,
    window: &mut Window,
    cx: &mut App,
) {
    let scale = (f32::from(bounds.size.width) / 40.).min(f32::from(bounds.size.height) / 16.);
    let paint = CanvasPaint {
        scene: Scene::default(),
        grid: GridSpec {
            unit: 1.,
            ..GridSpec::default()
        },
        view: Viewport {
            pan: (
                (f32::from(bounds.size.width) - 40. * scale) / 2.,
                (f32::from(bounds.size.height) - 16. * scale) / 2.,
            ),
            zoom: scale,
        },
        kind: ComposerGrid::Dots,
        every: 5,
        colours,
        overlay: Overlay::default(),
    };
    let frame = Frame {
        origin: bounds.origin,
        paint: &paint,
    };
    for shape in shapes {
        paint_shape(&frame, shape, window, cx);
    }
}
