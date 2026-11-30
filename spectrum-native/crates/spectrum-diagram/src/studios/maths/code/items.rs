//! Each thing of a vector drawing as its lines of TikZ: links, angles, circles, lines from
//! equations, axes, points with their labels, and a panel's lines in the order they're drawn.

use super::{
    Writer, bracket, dash_option, eq_line_ends, on, opacity_option, text_options, tick_values,
};
use crate::studios::kit::{P, Thickness, at, colour_option, num, width_option};
use crate::studios::maths::model::{
    Angle, Axes, Circle, Construction, Dash, EqLine, Frame, Item, Label, Link, Tips, VPoint,
    clip_line, right_corners, written,
};

impl Writer<'_> {
    #[allow(clippy::float_cmp, reason = "exactly halfway is written midway")]
    fn edge_label(&mut self, id: &str, label: Option<&Label>) -> String {
        let Some(label) = written(label) else {
            return String::new();
        };
        let pos = label.pos.unwrap_or(0.5);
        let side = match label.own_side() {
            Some(side) => side.to_owned(),
            None => self
                .spots
                .get(id)
                .map_or_else(|| "above".to_owned(), |s| s.code.clone()),
        };
        let mut options = vec![
            if pos == 0.5 {
                "midway".to_owned()
            } else {
                format!("pos={}", num(pos))
            },
            side,
        ];
        options.extend(text_options(&label.look));
        format!(
            " node[{}] {{{}}}",
            options.join(", "),
            self.tex(&label.text)
        )
    }

    fn link_code(&mut self, link: &Link, frame: Frame) -> String {
        let (a, b) = (self.name(&link.a), self.name(&link.b));
        if link.kind == "highlight" {
            let s = &link.stroke;
            let options = [
                width_option(s.width.as_ref().or(Some(&Thickness::Pt(2.5)))),
                colour_option(
                    Some(
                        s.colour
                            .as_deref()
                            .filter(|c| !c.is_empty())
                            .unwrap_or("blue!50"),
                    ),
                    "color",
                ),
                dash_option(s.dash.as_ref()),
                opacity_option(s.opacity, "opacity"),
            ];
            return format!("\\draw{} {a} -- {b};", bracket(&options));
        }
        let vector = link.kind == "vector";
        // a vector takes the line thickness while the Style has none for vectors
        let width = if vector {
            self.style
                .vector_width
                .as_ref()
                .or(self.style.width.as_ref())
        } else {
            self.style.width.as_ref()
        };
        let mut options = vec![self.arrow_option(&link.tips, vector)];
        options.extend(self.stroke_options(&link.stroke, width, None));
        options.push(self.middle_option(&link.tips, link.ticks));
        let options = bracket(&options);
        if link.kind == "line" {
            let Some((from, to)) = clip_line(self.place(&link.a), self.place(&link.b), frame)
            else {
                return String::new();
            };
            let label = self.edge_label(&link.id, link.label.as_ref());
            return format!("\\draw{options} {} -- {}{label};", at(from), at(to));
        }
        let label = self.edge_label(&link.id, link.label.as_ref());
        format!("\\draw{options} {a} -- {b}{label};")
    }

    /// An angle's arc (two for a double), with its label beside the arc's middle.
    fn angle_lines(&mut self, angle: &Angle) -> Vec<String> {
        let (v, a, b) = (
            self.place(&angle.at),
            self.place(&angle.from),
            self.place(&angle.to),
        );
        if v.dist(a) < 1e-9 || v.dist(b) < 1e-9 {
            return Vec::new();
        }
        self.angles = true;
        let r = angle.radius.unwrap_or(0.6);
        let mut look = vec!["draw".to_owned()];
        look.extend(self.look(&angle.stroke));
        let mut options = look.clone();
        if on(angle.arrow) {
            options.push("->".into());
        }
        options.push(format!("angle radius={}cm", num(r)));
        if let Some(label) = written(angle.label.as_ref()) {
            options.push(format!("angle eccentricity={}", num((r + 0.25) / r)));
            let text = self.tex(&label.text);
            options.push(format!("pic text={{{text}}}"));
            let text_look = text_options(&label.look);
            if !text_look.is_empty() {
                options.push(format!("pic text options={{{}}}", text_look.join(", ")));
            }
        }
        let corner = format!(
            "{{angle={}--{}--{}}}",
            self.plain(&angle.from),
            self.plain(&angle.at),
            self.plain(&angle.to)
        );
        let mut lines = vec![format!("\\pic{} {corner};", bracket(&options))];
        if on(angle.double) {
            look.push(format!("angle radius={}cm", num(r + 0.07)));
            lines.push(format!("\\pic{} {corner};", bracket(&look)));
        }
        lines
    }

    fn fill_options(fill: Option<&str>, opacity: Option<f64>) -> Vec<String> {
        let Some(fill) = fill.filter(|f| !f.is_empty()) else {
            return Vec::new();
        };
        let colour = colour_option(Some(fill), "fill");
        vec![
            if colour.is_empty() {
                "fill=black".into()
            } else {
                colour
            },
            opacity_option(opacity, "fill opacity"),
        ]
    }

    /// A circle, or its arc from one point anticlockwise round to another's side.
    fn circle_code(&self, circle: &Circle) -> String {
        let (c, p) = (self.place(&circle.centre), self.place(&circle.through));
        let r = c.dist(p);
        if r < 1e-9 {
            return String::new();
        }
        let mut options = Self::fill_options(circle.fill.as_deref(), circle.fill_opacity);
        options.extend(self.look(&circle.stroke));
        let options = bracket(&options);
        let Some(to) = circle.to.as_deref().filter(|to| !to.is_empty()) else {
            return format!(
                "\\draw{options} {} circle[radius={}];",
                self.name(&circle.centre),
                num(r)
            );
        };
        let t = self.place(to);
        let start = (p.y - c.y).atan2(p.x - c.x).to_degrees();
        let mut end = (t.y - c.y).atan2(t.x - c.x).to_degrees();
        while end <= start {
            end += 360.;
        }
        format!(
            "\\draw{options} {} arc[start angle={}, end angle={}, radius={}];",
            self.name(&circle.through),
            num(start),
            num(end),
            num(r)
        )
    }

    /// A line from its equation, out to its panel's frame.
    fn eq_line_code(&mut self, line: &EqLine) -> String {
        let frame = self.model.frame_of(&line.panel, self.places);
        let Some((from, to)) = eq_line_ends(line.a, line.b, line.c, frame) else {
            return String::new();
        };
        let look = bracket(&self.look(&line.stroke));
        let label = self.edge_label(&line.id, line.label.as_ref());
        format!("\\draw{look} {} -- {}{label};", at(from), at(to))
    }

    #[allow(clippy::float_cmp, reason = "a step of exactly 1 is TikZ's own")]
    fn axes_lines(&mut self, axes: &Axes) -> Vec<String> {
        let mut lines = Vec::new();
        let (x_name, y_name) = match &axes.names {
            Some([x, y]) => (self.tex(x), self.tex(y)),
            None => (self.tex("$x$"), self.tex("$y$")),
        };
        let step = axes.step.unwrap_or(1.);
        let ([x0, x1], [y0, y1]) = (axes.x, axes.y);
        if on(axes.grid) {
            let very_thin = Thickness::Named("very thin".into());
            let grid = [
                width_option(axes.grid_width.as_ref().or(Some(&very_thin))),
                colour_option(
                    Some(axes.grid_colour.as_deref().unwrap_or("gray!30")),
                    "color",
                ),
                if step == 1. {
                    String::new()
                } else {
                    format!("step={}", num(step))
                },
            ];
            lines.push(format!(
                "\\draw{} ({},{}) grid ({},{});",
                bracket(&grid),
                num(x0),
                num(y0),
                num(x1),
                num(y1)
            ));
        }
        let look = [
            colour_option(axes.colour.as_deref(), "color"),
            width_option(axes.width.as_ref()),
        ];
        let tips = Tips {
            end: axes.tip.clone(),
            ..Tips::default()
        };
        let mut arrows = vec![self.arrow_option(&tips, true)];
        arrows.extend(look.iter().cloned());
        let arrows = bracket(&arrows);
        lines.push(format!(
            "\\draw{arrows} ({},0) -- ({},0) node[right] {{{x_name}}};",
            num(x0),
            num(x1)
        ));
        lines.push(format!(
            "\\draw{arrows} (0,{}) -- (0,{}) node[above] {{{y_name}}};",
            num(y0),
            num(y1)
        ));
        // a tick at each step but 0
        let ticks = |[from, to]: [f64; 2]| {
            tick_values(from, to, step)
                .iter()
                .map(|t| num(*t))
                .collect::<Vec<_>>()
                .join(",")
        };
        let t = num(axes.tick.unwrap_or(0.08));
        let font = format!("\\{}", axes.numbers.as_deref().unwrap_or("small"));
        let tick_look = bracket(&look);
        if on(axes.ticks) {
            let (xs, ys) = (ticks(axes.x), ticks(axes.y));
            if !xs.is_empty() {
                lines.push(format!("\\foreach \\t in {{{xs}}} \\draw{tick_look} (\\t,{t}) -- (\\t,-{t}) node[below] {{{font} $\\t$}};"));
            }
            if !ys.is_empty() {
                lines.push(format!("\\foreach \\t in {{{ys}}} \\draw{tick_look} ({t},\\t) -- (-{t},\\t) node[left] {{{font} $\\t$}};"));
            }
        }
        if on(axes.origin) {
            lines.push("\\node[below left] at (0,0) {$O$};".into());
        }
        lines
    }

    /// A point's dot (filled, open or a cross) with its label, or the label alone.
    fn point_lines(&mut self, p: &VPoint) -> Vec<String> {
        let name = self.name(&p.id);
        let (options, text) = match written(p.label.as_ref()) {
            Some(label) => {
                let side = match label.side.as_deref().filter(|s| !s.is_empty()) {
                    Some(side) => match label.dist.filter(|d| *d != 0. && !d.is_nan()) {
                        Some(dist) => format!("{side}={}pt", num(dist)),
                        None => side.to_owned(),
                    },
                    None => self
                        .spots
                        .get(&p.id)
                        .map_or_else(|| "above right".to_owned(), |s| s.code.clone()),
                };
                let mut options = vec![side];
                options.extend(text_options(&label.look));
                (options.join(", "), self.tex(&label.text))
            }
            None => (String::new(), String::new()),
        };
        let node = format!("\\node[{options}] at {name} {{{text}}};");
        let labelled = !options.is_empty();
        if !p.dotted() {
            return if labelled { vec![node] } else { Vec::new() };
        }
        let size = p.size.unwrap_or(self.style.point_size);
        let r = format!("{}pt", num(size));
        let colour = colour_option(
            p.colour.as_deref().or(self.style.colour.as_deref()),
            "color",
        );
        // a node on a coloured dot's path would take its colour, so its label is a node of its own
        let on_path = if labelled && colour.is_empty() {
            format!(" node[{options}] {{{text}}}")
        } else {
            String::new()
        };
        let mut lines = match p.shape.as_deref() {
            Some("open") => vec![format!(
                "\\draw{} {name} circle ({r}){on_path};",
                bracket(&[colour.clone(), "fill=white".into()])
            )],
            Some("cross") => {
                let d = format!("{}pt", num(2. * size));
                let cross = format!(
                    "\\draw{} {name} ++(-{r},-{r}) -- ++({d},{d}) ++(-{d},0) -- ++({d},-{d});",
                    bracket(std::slice::from_ref(&colour))
                );
                return if labelled {
                    vec![cross, node]
                } else {
                    vec![cross]
                };
            }
            _ => vec![format!(
                "\\fill{} {name} circle ({r}){on_path};",
                bracket(std::slice::from_ref(&colour))
            )],
        };
        if labelled && !colour.is_empty() {
            lines.push(node);
        }
        lines
    }

    fn item_lines(&mut self, item: &Item, frame: Frame) -> Vec<String> {
        match item {
            Item::Link(link) => vec![self.link_code(link, frame)],
            Item::Polygon(polygon) => {
                let mut options = Self::fill_options(polygon.fill.as_deref(), polygon.fill_opacity);
                let [width, dash, _, _] = self.look(&polygon.stroke);
                // draw=: a bare colour would fill it too
                let colour = colour_option(
                    polygon
                        .stroke
                        .colour
                        .as_deref()
                        .or(self.style.colour.as_deref()),
                    "draw",
                );
                options.extend([
                    width,
                    dash,
                    colour,
                    opacity_option(polygon.stroke.opacity, "draw opacity"),
                ]);
                let path: Vec<String> = polygon.points.iter().map(|id| self.name(id)).collect();
                vec![format!(
                    "\\draw{} {} -- cycle;",
                    bracket(&options),
                    path.join(" -- ")
                )]
            }
            Item::Drop(drop) => {
                let dashed = Dash::Named("dashed".into());
                let look = bracket(&self.stroke_options(
                    &drop.stroke,
                    self.style.width.as_ref(),
                    Some(&dashed),
                ));
                let (from, name) = (self.name(&drop.from), self.plain(&drop.from));
                // to both: across to the y axis, the point, down to the x axis
                vec![if drop.axis == "both" {
                    format!("\\draw{look} ({name} -| 0,0) -- {from} -- ({name} |- 0,0);")
                } else {
                    let to = if drop.axis == "x" { "|-" } else { "-|" };
                    format!("\\draw{look} {from} -- ({name} {to} 0,0);")
                }]
            }
            Item::Angle(angle) => self.angle_lines(angle),
            Item::Circle(circle) => vec![self.circle_code(circle)],
            Item::EqLine(line) => vec![self.eq_line_code(line)],
            Item::Right(mark) => {
                let corners = right_corners(
                    self.place(&mark.at),
                    self.place(&mark.toward),
                    on(mark.flip),
                );
                vec![format!(
                    "\\draw{} {};",
                    bracket(&self.look(&mark.stroke)),
                    corners.map(at).join(" -- ")
                )]
            }
            Item::Text(note) => {
                let text = self.tex(&note.text);
                vec![format!(
                    "\\node{} at {} {{{text}}};",
                    bracket(&text_options(&note.look)),
                    at(P::new(note.x, note.y))
                )]
            }
            Item::Axes(axes) => self.axes_lines(axes),
        }
    }

    pub(super) fn panel_lines(&mut self, panel: &str, ordered: &[&VPoint]) -> Vec<String> {
        /// The order things are drawn in, bottom first: highlights under the lines, dots and
        /// labels on top.
        const LAYERS: [&str; 12] = [
            "axes",
            "highlight",
            "polygon",
            "circle",
            "line",
            "eqline",
            "segment",
            "drop",
            "right",
            "angle",
            "vector",
            "text",
        ];
        let model = self.model;
        let mut lines = Vec::new();
        let points: Vec<&VPoint> = ordered
            .iter()
            .copied()
            .filter(|p| p.panel == panel && self.there(&p.id))
            .collect();
        for p in &points {
            let place = match &p.of {
                Some(of) => self.construction_code(of, p),
                None => at(p.at()),
            };
            lines.push(format!("\\coordinate ({}) at {place};", self.plain(&p.id)));
        }
        let frame = model.frame_of(panel, self.places);
        let items: Vec<&Item> = model
            .items
            .iter()
            .filter(|i| model.panel_of(i) == panel && i.points().iter().all(|id| self.there(id)))
            .collect();
        for layer in LAYERS {
            for item in items.iter().filter(|i| i.kind() == layer) {
                lines.extend(self.item_lines(item, frame));
            }
        }
        // the ratio's parts, named along the segment
        for p in &points {
            if let Some(Construction::Ratio {
                a,
                b,
                m,
                n,
                marks: Some(marks),
            }) = &p.of
                && !marks.is_empty()
            {
                let me = self.name(&p.id);
                lines.push(format!(
                    "\\path {} -- {me} node[midway, {marks}] {{${}$}};",
                    self.name(a),
                    num(*m)
                ));
                lines.push(format!(
                    "\\path {me} -- {} node[midway, {marks}] {{${}$}};",
                    self.name(b),
                    num(*n)
                ));
            }
        }
        for p in &points {
            lines.extend(self.point_lines(p));
        }
        lines.retain(|l| !l.is_empty());
        lines
    }
}
