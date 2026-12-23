use serde::{Deserialize, Serialize};

use super::eval::{Expression, number};

pub const MAX_SERIES: usize = 9;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    #[default]
    Function,
    #[serde(alias = "file")]
    Data,
    Parametric,
    Polar,
    Piecewise,
    Signal,
    Quiver,
    Points,
    Fit,
    Surface,
    Histogram,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    pub expr: String,
    pub from: String,
    pub to: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent switches in the 2.8.1 JSON"
)]
pub struct Series {
    pub id: String,
    pub source: Source,
    pub expr: String,
    pub from: String,
    pub to: String,
    pub samples: f64,
    pub file: String,
    pub x: String,
    pub y: String,
    pub legend: String,
    pub line: String,
    pub marks: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub mark: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub colour: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub expr_x: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pieces: Vec<Piece>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub signal: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub amplitude: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub period: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub duty: String,
    #[serde(skip_serializing_if = "is_false")]
    pub stem: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub normalise: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub points: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub of: String,
    #[serde(skip_serializing_if = "is_false")]
    pub origin: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub smooth: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub bars: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub yerr: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sep: String,
    #[serde(skip_serializing_if = "is_false")]
    pub breaks: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub inline: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub y_from: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub y_to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bins: Option<u32>,
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "Serde skip predicate signature"
)]
fn is_false(value: &bool) -> bool {
    !value
}

impl Default for Series {
    fn default() -> Self {
        Self::new("s1")
    }
}

impl Series {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            source: Source::Function,
            expr: "x^2".into(),
            from: "-2".into(),
            to: "2".into(),
            samples: 100.,
            file: String::new(),
            x: String::new(),
            y: String::new(),
            legend: String::new(),
            line: "solid".into(),
            marks: false,
            mark: String::new(),
            colour: String::new(),
            expr_x: String::new(),
            pieces: Vec::new(),
            signal: String::new(),
            amplitude: String::new(),
            period: String::new(),
            duty: String::new(),
            stem: false,
            normalise: false,
            points: String::new(),
            of: String::new(),
            origin: false,
            smooth: false,
            bars: false,
            yerr: String::new(),
            sep: String::new(),
            breaks: false,
            inline: String::new(),
            y_from: String::new(),
            y_to: String::new(),
            bins: None,
        }
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub(crate) fn sample_count(&self, fallback: u32, max: u32) -> u32 {
        let rounded = self.samples.round();
        if rounded == 0. || !rounded.is_finite() {
            fallback
        } else {
            rounded.clamp(2., f64::from(max)) as u32
        }
    }

    #[must_use]
    pub fn with_source(mut self, source: Source) -> Self {
        self.marks = source == Source::Points;
        match source {
            Source::Parametric | Source::Polar => {
                if source == Source::Parametric && self.expr_x.is_empty() {
                    self.expr_x = "cos(t)".into();
                }
                self.expr = if source == Source::Polar {
                    "1+cos(t)"
                } else {
                    "sin(t)"
                }
                .into();
                self.from = "0".into();
                self.to = "2*pi".into();
            }
            Source::Piecewise if self.pieces.is_empty() => {
                self.pieces = [("-x", "-2", "0"), ("x^2", "0", "2")]
                    .map(|(expr, from, to)| Piece {
                        expr: expr.into(),
                        from: from.into(),
                        to: to.into(),
                    })
                    .into();
            }
            Source::Signal => {
                for (field, value) in [
                    (&mut self.signal, "square"),
                    (&mut self.amplitude, "1"),
                    (&mut self.period, "2"),
                    (&mut self.duty, "0.5"),
                ] {
                    if field.is_empty() {
                        *field = value.into();
                    }
                }
                self.from = "0".into();
                self.to = "6".into();
            }
            Source::Quiver => {
                self.expr_x = "1".into();
                self.expr = "x - y".into();
                self.from = "-2".into();
                self.to = "2".into();
                self.samples = 15.;
                self.normalise = true;
            }
            Source::Function if self.source != Source::Data => {
                self.expr = "x^2".into();
                self.from = "-2".into();
                self.to = "2".into();
                self.samples = 100.;
            }
            Source::Points if self.points.is_empty() => {
                self.points = "0, 1\n1, 3\n2, 4\n3, 7".into();
            }
            Source::Fit => {
                self.from.clear();
                self.to.clear();
            }
            Source::Surface => {
                self.expr = "x^2+y^2".into();
                self.from = "-2".into();
                self.to = "2".into();
                self.samples = 25.;
            }
            Source::Histogram if self.points.is_empty() => {
                self.points = "1, 2, 2, 3, 3, 3, 4, 4, 5".into();
                self.bins = Some(5);
            }
            _ => {}
        }
        self.source = source;
        self
    }

    pub fn options_expanded(&self) -> bool {
        self.line != "solid"
            || (self.marks && self.source != Source::Points)
            || self.stem
            || self.breaks
            || self.smooth
            || self.bars
            || [&self.mark, &self.colour, &self.yerr]
                .iter()
                .any(|s| !s.is_empty())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AnnotationKind {
    #[default]
    Point,
    Tangent,
    Secant,
    Line,
    Area,
    Label,
}

impl AnnotationKind {
    /// The key the 2.8.1 JSON and the inspector's Kind menu use.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Point => "point",
            Self::Tangent => "tangent",
            Self::Secant => "secant",
            Self::Line => "line",
            Self::Area => "area",
            Self::Label => "label",
        }
    }

    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "point" => Some(Self::Point),
            "tangent" => Some(Self::Tangent),
            "secant" => Some(Self::Secant),
            "line" => Some(Self::Line),
            "area" => Some(Self::Area),
            "label" => Some(Self::Label),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Annotation {
    pub id: String,
    pub kind: AnnotationKind,
    pub series: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub series2: String,
    pub at: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub to: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub axis: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub place: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub colour: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent switches in the 2.8.1 JSON"
)]
pub struct PlotModel {
    pub series: Vec<Series>,
    pub title: String,
    pub xlabel: String,
    pub ylabel: String,
    pub xmin: String,
    pub xmax: String,
    pub ymin: String,
    pub ymax: String,
    pub grid: String,
    pub legend_pos: String,
    pub width: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub axes: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub xmode: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub ymode: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub xticks: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub yticks: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub annotations: Vec<Annotation>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub height: String,
    #[serde(skip_serializing_if = "is_false")]
    pub equal: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub x_reverse: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub bw: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub tick_plain: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tick_decimals: String,
    #[serde(skip_serializing_if = "is_false")]
    pub tick_comma: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub zlabel: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub panels: Vec<PlotModel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_columns: Option<usize>,
}

impl Default for PlotModel {
    fn default() -> Self {
        Self {
            series: vec![Series::default()],
            title: String::new(),
            xlabel: "$x$".into(),
            ylabel: "$y$".into(),
            xmin: String::new(),
            xmax: String::new(),
            ymin: String::new(),
            ymax: String::new(),
            grid: "major".into(),
            legend_pos: "outer north east".into(),
            width: String::new(),
            axes: String::new(),
            xmode: String::new(),
            ymode: String::new(),
            xticks: String::new(),
            yticks: String::new(),
            annotations: Vec::new(),
            height: String::new(),
            equal: false,
            x_reverse: false,
            bw: false,
            tick_plain: false,
            tick_decimals: String::new(),
            tick_comma: false,
            zlabel: String::new(),
            panels: Vec::new(),
            group_columns: None,
        }
    }
}

impl PlotModel {
    pub fn options_expanded(&self) -> bool {
        self.grid != "major"
            || self.equal
            || self.x_reverse
            || self.bw
            || self.tick_plain
            || self.tick_comma
            || [
                &self.width,
                &self.height,
                &self.axes,
                &self.xmode,
                &self.ymode,
                &self.xticks,
                &self.yticks,
                &self.tick_decimals,
            ]
            .iter()
            .any(|s| !s.is_empty())
    }

    pub fn is_newer(&self) -> bool {
        !self.annotations.is_empty()
            || [
                &self.axes,
                &self.xmode,
                &self.ymode,
                &self.xticks,
                &self.yticks,
            ]
            .iter()
            .any(|s| !s.is_empty())
            || self
                .series
                .iter()
                .any(|s| !matches!(s.source, Source::Function | Source::Data) || s.stem)
    }

    pub fn needs_version_5(&self) -> bool {
        !self.height.is_empty()
            || self.equal
            || self.x_reverse
            || self.bw
            || self.tick_plain
            || !self.tick_decimals.is_empty()
            || self.tick_comma
            || self.legend_pos == "below"
            || self.series.iter().any(|s| {
                matches!(s.source, Source::Points | Source::Fit)
                    || matches!(s.line.as_str(), "none" | "dashdotted")
                    || s.smooth
                    || s.bars
                    || s.breaks
                    || [&s.mark, &s.yerr, &s.sep].iter().any(|v| !v.is_empty())
            })
            || self.annotations.iter().any(|a| {
                [&a.at, &a.to]
                    .iter()
                    .any(|value| number(value).is_none() && Expression::constant(value).is_some())
                    || (a.kind == AnnotationKind::Area
                        && [&a.series, &a.series2].iter().any(|id| {
                            !id.is_empty()
                                && !self
                                    .series
                                    .iter()
                                    .any(|s| &s.id == *id && s.source == Source::Function)
                        }))
            })
    }

    pub fn group_width(&self) -> usize {
        self.group_columns
            .unwrap_or(2)
            .clamp(1, self.panels.len().max(1))
    }
}
