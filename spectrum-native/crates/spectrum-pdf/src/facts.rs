//! What Tools › Review reads from a PDF (2.8's `pdfFacts.ts`, with PDFium): its version, encryption, title,
//! author and language, bookmarks and tags, the fonts its text uses, and each page's size, text, characters set
//! under 6 pt and text past its edge. Read-only; the file is read into memory and closed again.

use crate::engine::PdfError;
use pdfium_render::prelude::{
    PdfDocument, PdfDocumentMetadataTagType, PdfPageObjectsCommon, PdfSecurityHandlerRevision,
    Pdfium, PdfiumError, PdfiumInternalError,
};
use std::path::Path;

/// TeX's 6 pt is 5.978 of the PDF's points (6 × 72/72.27): text set at exactly that (footnotes on slides, review
/// line numbers) isn't small.
const SMALL: f32 = 6.0 * 72.0 / 72.27 - 0.01;

/// One page as Review measures it, in points.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageFacts {
    pub width: f32,
    pub height: f32,
    /// Visible characters.
    pub chars: usize,
    /// Characters set under 6 pt.
    pub small_chars: usize,
    /// Upright text running past the page's edge.
    pub outside: bool,
    /// The text, in the order a screen reader gets it.
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FontFacts {
    pub name: String,
    pub embedded: bool,
    pub type3: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PdfFacts {
    /// "1.5", from the file's header.
    pub version: String,
    pub encrypted: bool,
    pub title: String,
    pub author: String,
    pub lang: String,
    /// It has bookmarks.
    pub outline: bool,
    pub tagged: bool,
    /// The fonts the pages' text uses, once each; `None` when they couldn't be read.
    pub fonts: Option<Vec<FontFacts>>,
    /// Empty when a password kept the pages shut.
    pub pages: Vec<PageFacts>,
}

/// "1.5" from `%PDF-1.5` in the first KB.
fn version_of(bytes: &[u8]) -> String {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]);
    head.find("%PDF-")
        .and_then(|at| head.get(at + 5..at + 8))
        .filter(|v| {
            let b = v.as_bytes();
            b[0].is_ascii_digit() && b[1] == b'.' && b[2].is_ascii_digit()
        })
        .unwrap_or_default()
        .to_owned()
}

pub(crate) fn read(pdfium: &Pdfium, path: &Path) -> Result<PdfFacts, PdfError> {
    let fail = |detail: String| PdfError::Open {
        path: path.to_path_buf(),
        detail,
    };
    let bytes = std::fs::read(path).map_err(|e| fail(e.to_string()))?;
    let version = version_of(&bytes);
    let doc = match pdfium.load_pdf_from_byte_vec(bytes, None) {
        Ok(doc) => doc,
        Err(PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError)) => {
            return Ok(PdfFacts {
                version,
                encrypted: true,
                ..PdfFacts::default()
            });
        }
        Err(e) => return Err(fail(e.to_string())),
    };
    let meta = |tag| {
        doc.metadata()
            .get(tag)
            .map(|t| t.value().trim().to_owned())
            .unwrap_or_default()
    };
    let mut facts = PdfFacts {
        version,
        encrypted: doc
            .permissions()
            .security_handler_revision()
            .is_ok_and(|r| r != PdfSecurityHandlerRevision::Unprotected),
        title: meta(PdfDocumentMetadataTagType::Title),
        author: meta(PdfDocumentMetadataTagType::Author),
        lang: doc.catalog().get_language().unwrap_or_default(),
        outline: doc.bookmarks().root().is_some(),
        tagged: doc.catalog().is_tagged(),
        fonts: None,
        pages: Vec::new(),
    };
    facts.fonts = pages(&doc, &mut facts.pages);
    Ok(facts)
}

/// Each page's facts into `out`; the fonts, or `None` when one couldn't be read.
// ponytail: text in form XObjects (an included PDF figure) isn't walked for its fonts; pdf.js did walk them
fn pages(doc: &PdfDocument<'_>, out: &mut Vec<PageFacts>) -> Option<Vec<FontFacts>> {
    let mut fonts: Vec<FontFacts> = Vec::new();
    let mut readable = true;
    for page in doc.pages().iter() {
        let (width, height) = (page.width().value, page.height().value);
        let mut facts = PageFacts {
            width,
            height,
            ..PageFacts::default()
        };
        let frame = crate::frame::PageFrame::of(&page);
        if let Ok(text) = page.text() {
            text.all().trim().clone_into(&mut facts.text);
            for ch in text.chars().iter() {
                if ch.unicode_char().is_none_or(char::is_whitespace) {
                    continue;
                }
                facts.chars += 1;
                if ch.scaled_font_size().value < SMALL {
                    facts.small_chars += 1;
                }
                // upright text only, as 2.8: a rotated run's box would need turning first
                if !facts.outside
                    && ch.angle_degrees().is_ok_and(|a| a.abs() < 0.01)
                    && let (Ok(b), Ok(frame)) = (ch.loose_bounds(), &frame)
                {
                    let b = frame.rect(0, &b);
                    facts.outside = b.x < -1.0
                        || b.x + b.width > width + 1.0
                        || b.y < -1.0
                        || b.y + b.height > height + 1.0;
                }
            }
        }
        for object in page.objects().iter() {
            let Some(text) = object.as_text_object() else {
                continue;
            };
            let font = text.font();
            let name = font.name();
            if fonts.iter().any(|f| f.name == name) {
                continue;
            }
            match font.is_embedded() {
                // PDFium counts a Type 3 font as embedded, though it has no font file
                Ok(embedded) => fonts.push(FontFacts {
                    type3: embedded && font.data().is_ok_and(|d| d.is_empty()),
                    name,
                    embedded,
                }),
                Err(_) => readable = false,
            }
        }
        out.push(facts);
    }
    readable.then_some(fonts)
}

#[cfg(test)]
mod tests {
    use super::version_of;

    #[test]
    fn the_version_comes_from_the_header() {
        assert_eq!(version_of(b"%PDF-1.5\n%\xe2\xe3"), "1.5");
        assert_eq!(version_of(b"\xef\xbb\xbf%PDF-2.0\n"), "2.0");
        assert_eq!(version_of(b"not a pdf"), "");
    }
}
