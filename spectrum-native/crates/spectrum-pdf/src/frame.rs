//! Where a page's own coordinates are on the page as it is drawn. PDF counts from the foot of a page before its
//! `/Rotate` and crop box; everything else here counts points from the top left of what PDFium draws. Every box
//! read from a page goes through its [`PageFrame`], and so do SyncTeX's.

use crate::engine::PdfError;
use crate::text::PageBox;
use pdfium_render::prelude::{PdfPage, PdfPoints, PdfRect, PdfRenderConfig};

/// PDFium gives whole pixels: a page is measured at this many to a point.
const FINE: f32 = 100.;

/// How a page is turned and cropped.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageFrame {
    /// Where the page's origin is drawn, and where a point to the right of it and one above it go.
    origin: (f32, f32),
    right: (f32, f32),
    up: (f32, f32),
    /// The sheet's top left before it is turned or cropped: where TeX and SyncTeX count from.
    sheet: (f32, f32),
}

impl PageFrame {
    pub(crate) fn of(page: &PdfPage<'_>) -> Result<Self, String> {
        let config = PdfRenderConfig::new().set_fixed_size(
            (page.width().value * FINE).round() as i32,
            (page.height().value * FINE).round() as i32,
        );
        let drawn = |x: f32, y: f32| {
            page.points_to_pixels(PdfPoints::new(x), PdfPoints::new(y), &config)
                .map(|(x, y)| (x as f32 / FINE, y as f32 / FINE))
                .map_err(|e| e.to_string())
        };
        // far apart, so that the rounding counts for nothing
        let far = 1000.;
        let origin = drawn(0., 0.)?;
        let step = |to: (f32, f32)| ((to.0 - origin.0) / far, (to.1 - origin.1) / far);
        let boxes = page.boundaries();
        let sheet = boxes
            .media()
            .or_else(|_| boxes.bounding())
            .map_err(|e| e.to_string())?
            .bounds;
        Ok(Self {
            origin,
            right: step(drawn(far, 0.)?),
            up: step(drawn(0., far)?),
            sheet: (sheet.left().value, sheet.top().value),
        })
    }

    /// Where a point in the page's own coordinates is drawn.
    pub(crate) fn point(&self, x: f32, y: f32) -> (f32, f32) {
        (
            self.origin.0 + x * self.right.0 + y * self.up.0,
            self.origin.1 + x * self.right.1 + y * self.up.1,
        )
    }

    /// Where a rectangle in the page's own coordinates is drawn, on page `page`.
    pub(crate) fn rect(&self, page: usize, rect: &PdfRect) -> PageBox {
        self.corners(
            page,
            (rect.left().value, rect.top().value),
            (rect.right().value, rect.bottom().value),
        )
    }

    fn corners(&self, page: usize, a: (f32, f32), b: (f32, f32)) -> PageBox {
        let (a, b) = (self.point(a.0, a.1), self.point(b.0, b.1));
        PageBox {
            page,
            x: a.0.min(b.0),
            y: a.1.min(b.1),
            width: (a.0 - b.0).abs(),
            height: (a.1 - b.1).abs(),
        }
    }

    /// Where a box of SyncTeX's (from the top left of the sheet TeX set) is drawn.
    #[must_use]
    pub fn from_tex(&self, b: &PageBox) -> PageBox {
        let at = |x: f32, y: f32| (self.sheet.0 + x, self.sheet.1 - y);
        self.corners(b.page, at(b.x, b.y), at(b.x + b.width, b.y + b.height))
    }

    /// The point of the sheet TeX set that is drawn at `x`, `y`.
    pub fn to_tex(&self, x: f32, y: f32) -> (f32, f32) {
        let (dx, dy) = (x - self.origin.0, y - self.origin.1);
        let det = self.right.0 * self.up.1 - self.up.0 * self.right.1;
        let page_x = (dx * self.up.1 - dy * self.up.0) / det;
        let page_y = (dy * self.right.0 - dx * self.right.1) / det;
        (page_x - self.sheet.0, self.sheet.1 - page_y)
    }
}

pub(crate) fn frame(page: &PdfPage<'_>, index: usize) -> Result<PageFrame, PdfError> {
    PageFrame::of(page).map_err(|detail| PdfError::Text {
        page: u32::try_from(index + 1).unwrap_or(u32::MAX),
        detail,
    })
}
