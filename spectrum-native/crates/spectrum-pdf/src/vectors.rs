//! A page's vector content: its paths, stretch by stretch, and its text objects, so a caller can
//! draw the page itself at any size, turn and colour (the Diagram Composer's symbols, which TeX
//! draws a page each). Everything is in points from the page's top left with y down, each
//! object's matrix applied. Images, shadings and clipping aren't read.

use crate::engine::PdfError;
use pdfium_render::prelude::{
    PdfColor, PdfMatrix, PdfPage, PdfPageObject, PdfPageObjectCommon, PdfPageObjectsCommon,
    PdfPageText, PdfPathFillMode, PdfPathSegmentType, PdfPathSegments, PdfPoints,
};

/// Red, green, blue and opacity.
pub type Rgba = [u8; 4];

/// One stretch of a path.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathStep {
    Move {
        x: f32,
        y: f32,
    },
    Line {
        x: f32,
        y: f32,
    },
    /// A cubic Bézier from where the path is.
    Curve {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        x: f32,
        y: f32,
    },
    Close,
}

/// How a path's line is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct PathStroke {
    pub colour: Rgba,
    /// In points, after the object's matrix.
    pub width: f32,
    /// On and off lengths in points; empty for a solid line.
    pub dash: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PagePath {
    pub steps: Vec<PathStep>,
    /// Its fill, when it is filled.
    pub fill: Option<Rgba>,
    /// Its line, when it is stroked.
    pub stroke: Option<PathStroke>,
}

/// One text object: a run of letters in one font.
#[derive(Debug, Clone, PartialEq)]
pub struct PageWord {
    pub text: String,
    /// Its box.
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// The font's size in points, after the object's matrix.
    pub size: f32,
    pub colour: Rgba,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PageMark {
    Path(PagePath),
    Text(PageWord),
}

/// A page's paths and text, in drawing order: later marks are over earlier ones.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageVectors {
    pub width: f32,
    pub height: f32,
    pub marks: Vec<PageMark>,
}

fn rgba(colour: PdfColor) -> Rgba {
    [colour.red(), colour.green(), colour.blue(), colour.alpha()]
}

/// How much a matrix scales lengths (a line's width, a font's size).
fn scale_of(matrix: &PdfMatrix) -> f32 {
    (matrix.a() * matrix.d() - matrix.b() * matrix.c())
        .abs()
        .sqrt()
}

/// Form objects nest; a page TeX wrote has none or one level.
const DEEPEST: u8 = 8;

struct Reader<'a> {
    frame: crate::frame::PageFrame,
    text: Option<PdfPageText<'a>>,
    marks: Vec<PageMark>,
}

impl Reader<'_> {
    /// A point of an object under `matrix`, from the page's top left.
    fn at(&self, matrix: &PdfMatrix, x: PdfPoints, y: PdfPoints) -> (f32, f32) {
        let (x, y) = matrix.apply_to_points(x, y);
        self.frame.point(x.value, y.value)
    }

    fn object(&mut self, object: &PdfPageObject<'_>, outer: &PdfMatrix, depth: u8) {
        if let Some(path) = object.as_path_object() {
            let Ok(own) = path.matrix() else { return };
            let matrix = own.multiply(*outer);
            let mut steps = Vec::new();
            let mut curve = Vec::with_capacity(3);
            for segment in path.segments().iter() {
                let (x, y) = self.at(&matrix, segment.x(), segment.y());
                match segment.segment_type() {
                    PdfPathSegmentType::MoveTo => steps.push(PathStep::Move { x, y }),
                    PdfPathSegmentType::LineTo => steps.push(PathStep::Line { x, y }),
                    // PDFium gives a curve as three points: its two controls, then its end
                    PdfPathSegmentType::BezierTo => {
                        curve.push((x, y));
                        if let [(x1, y1), (x2, y2), (x, y)] = curve[..] {
                            steps.push(PathStep::Curve {
                                x1,
                                y1,
                                x2,
                                y2,
                                x,
                                y,
                            });
                            curve.clear();
                        }
                    }
                    PdfPathSegmentType::Unknown => {}
                }
                if segment.is_close() {
                    steps.push(PathStep::Close);
                }
            }
            let filled = !matches!(path.fill_mode(), Ok(PdfPathFillMode::None) | Err(_));
            let stroked = path.is_stroked().unwrap_or(false);
            let fill = path.fill_color().ok().filter(|_| filled).map(rgba);
            let stroke = path
                .stroke_color()
                .ok()
                .filter(|_| stroked)
                .map(|colour| PathStroke {
                    colour: rgba(colour),
                    width: path.stroke_width().map_or(0., |w| w.value) * scale_of(&matrix),
                    dash: path
                        .dash_array()
                        .map(|dash| dash.iter().map(|d| d.value * scale_of(&matrix)).collect())
                        .unwrap_or_default(),
                });
            if !steps.is_empty() && (fill.is_some() || stroke.is_some()) {
                self.marks.push(PageMark::Path(PagePath {
                    steps,
                    fill,
                    stroke,
                }));
            }
        } else if let Some(word) = object.as_text_object() {
            let text = self
                .text
                .as_ref()
                .map(|page| page.for_object(word))
                .unwrap_or_default();
            let (Ok(bounds), true) = (word.bounds(), word.is_visible()) else {
                return;
            };
            if text.trim().is_empty() {
                return;
            }
            let drawn = self.frame.rect(0, &bounds.transform(*outer).to_rect());
            self.marks.push(PageMark::Text(PageWord {
                text,
                x: drawn.x,
                y: drawn.y,
                width: drawn.width,
                height: drawn.height,
                size: word.scaled_font_size().value * scale_of(outer),
                colour: word.fill_color().map_or([0, 0, 0, 255], rgba),
            }));
        } else if let Some(form) = object.as_x_object_form_object()
            && depth < DEEPEST
            && let Ok(own) = form.matrix()
        {
            let matrix = own.multiply(*outer);
            for index in 0..form.len() {
                if let Ok(child) = form.get(index) {
                    self.object(&child, &matrix, depth + 1);
                }
            }
        }
    }
}

/// Reads a loaded page (0-based `page`, for the error).
pub(crate) fn read(loaded: &PdfPage<'_>, page: u32) -> Result<PageVectors, PdfError> {
    let (width, height) = (loaded.width().value, loaded.height().value);
    let mut reader = Reader {
        frame: crate::frame::frame(loaded, page as usize)?,
        // a page without text still reads its paths
        text: loaded.text().ok(),
        marks: Vec::new(),
    };
    let objects = loaded.objects();
    for index in 0..objects.len() {
        let object = objects.get(index).map_err(|e| PdfError::Text {
            page: page + 1,
            detail: e.to_string(),
        })?;
        reader.object(&object, &PdfMatrix::IDENTITY, 0);
    }
    Ok(PageVectors {
        width,
        height,
        marks: reader.marks,
    })
}
