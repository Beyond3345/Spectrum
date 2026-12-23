//! What a PDF says about getting round it, read on the PDFium thread: its bookmarks (the sidebar's
//! Contents), each page's links, and where a search's words are. Types here are plain data; the
//! PDFium calls take the engine's open document.

use crate::engine::PdfError;
use crate::frame::{PageFrame, frame};
use crate::text::{PageBox, find_all, match_boxes};
use pdfium_render::prelude::{
    PdfActionType, PdfBookmark, PdfDestination, PdfDestinationViewSettings, PdfDocument, PdfPage,
};
use std::collections::HashMap;

/// A place in the PDF: a page (0-based) and, when the PDF names one, a height on it in points
/// from its top.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PdfTarget {
    pub page: usize,
    pub y: Option<f32>,
}

/// One bookmark of the PDF's outline, in reading order.
#[derive(Debug, Clone, PartialEq)]
pub struct OutlineEntry {
    pub title: String,
    /// 0 for a top-level entry.
    pub level: usize,
    /// `None` for an entry that goes nowhere in this PDF.
    pub target: Option<PdfTarget>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LinkTarget {
    /// Somewhere in this PDF: contents, `\ref`, `\eqref`, `\cite`.
    Page(PdfTarget),
    /// A web address (or `mailto:`), for the browser.
    Web(String),
    /// Another document (`\externaldocument` with xr-hyper) or a file to launch.
    Document,
}

/// A link's area on its page and where it goes.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfLink {
    pub area: PageBox,
    pub target: LinkTarget,
}

/// Most matches a search marks (2.8's limit).
pub const MAX_MATCHES: usize = 1000;

/// The frames of the pages that places are on, each read once.
struct Frames<'a, 'd> {
    doc: &'a PdfDocument<'d>,
    seen: HashMap<i32, Option<PageFrame>>,
}

impl<'a, 'd> Frames<'a, 'd> {
    fn new(doc: &'a PdfDocument<'d>) -> Self {
        Self {
            doc,
            seen: HashMap::new(),
        }
    }

    fn get(&mut self, index: i32) -> Option<PageFrame> {
        *self.seen.entry(index).or_insert_with(|| {
            let page = self.doc.pages().get(index).ok()?;
            PageFrame::of(&page).ok()
        })
    }
}

fn target(frames: &mut Frames<'_, '_>, dest: &PdfDestination<'_>) -> Option<PdfTarget> {
    let index = dest.page_index().ok()?;
    let page = usize::try_from(index).ok()?;
    // on a turned page the way down is the page's own way across
    let at = match dest.view_settings().ok()? {
        PdfDestinationViewSettings::SpecificCoordinatesAndZoom(x, Some(y), _) => {
            Some((x.map_or(0., |x| x.value), y.value))
        }
        PdfDestinationViewSettings::FitPageHorizontallyToWindow(Some(y))
        | PdfDestinationViewSettings::FitBoundsHorizontallyToWindow(Some(y)) => Some((0., y.value)),
        PdfDestinationViewSettings::FitPageToRectangle(rect) => {
            let drawn = frames.get(index)?.rect(page, &rect);
            return Some(PdfTarget {
                page,
                y: Some(drawn.y.max(0.)),
            });
        }
        _ => None,
    };
    let y = match at {
        Some((x, y)) => Some(frames.get(index)?.point(x, y).1.max(0.)),
        None => None,
    };
    Some(PdfTarget { page, y })
}

fn bookmark_target(frames: &mut Frames<'_, '_>, mark: &PdfBookmark<'_>) -> Option<PdfTarget> {
    if let Some(dest) = mark.destination() {
        return target(frames, &dest);
    }
    let action = mark.action()?;
    let local = action.as_local_destination_action()?;
    target(frames, &local.destination().ok()?)
}

/// The PDF's bookmarks, depth first; empty when it has none (no hyperref).
pub(crate) fn outline(doc: &PdfDocument<'_>) -> Vec<OutlineEntry> {
    fn walk(
        frames: &mut Frames<'_, '_>,
        first: Option<PdfBookmark<'_>>,
        level: usize,
        out: &mut Vec<OutlineEntry>,
    ) {
        let mut next = first;
        // a corrupt outline can loop: stop at a generous size
        while let Some(mark) = next {
            if out.len() > 5000 {
                return;
            }
            out.push(OutlineEntry {
                title: mark.title().unwrap_or_default().trim().to_owned(),
                level,
                target: bookmark_target(frames, &mark),
            });
            if level < 16 {
                walk(frames, mark.first_child(), level + 1, out);
            }
            next = mark.next_sibling();
        }
    }
    let mut out = Vec::new();
    let first = doc.bookmarks().root();
    walk(&mut Frames::new(doc), first, 0, &mut out);
    out
}

/// A page's links.
pub(crate) fn links(
    doc: &PdfDocument<'_>,
    page: &PdfPage<'_>,
    index: usize,
) -> Result<Vec<PdfLink>, PdfError> {
    let frame = frame(page, index)?;
    let mut frames = Frames::new(doc);
    let mut out = Vec::new();
    for link in page.links().iter() {
        let Ok(rect) = link.rect() else { continue };
        let found = if let Some(dest) = link.destination() {
            target(&mut frames, &dest).map(LinkTarget::Page)
        } else if let Some(action) = link.action() {
            match action.action_type() {
                PdfActionType::GoToDestinationInSameDocument => action
                    .as_local_destination_action()
                    .and_then(|a| a.destination().ok())
                    .and_then(|d| target(&mut frames, &d))
                    .map(LinkTarget::Page),
                PdfActionType::Uri => action
                    .as_uri_action()
                    .and_then(|a| a.uri().ok())
                    .map(LinkTarget::Web),
                PdfActionType::GoToDestinationInRemoteDocument | PdfActionType::Launch => {
                    Some(LinkTarget::Document)
                }
                _ => None,
            }
        } else {
            None
        };
        if let Some(target) = found {
            out.push(PdfLink {
                area: frame.rect(index, &rect),
                target,
            });
        }
    }
    Ok(out)
}

/// A page's letters with their boxes (generated breaks have none).
pub(crate) fn page_letters(
    page: &PdfPage<'_>,
    index: usize,
) -> Result<crate::select::Letters, PdfError> {
    let frame = frame(page, index)?;
    let text = page.text().map_err(|e| PdfError::Text {
        page: u32::try_from(index + 1).unwrap_or(u32::MAX),
        detail: e.to_string(),
    })?;
    Ok(text
        .chars()
        .iter()
        .map(|c| {
            let rect = c.loose_bounds().ok().map(|r| frame.rect(index, &r));
            (c.unicode_char().unwrap_or(' '), rect)
        })
        .collect())
}

/// Every match of `query` on a page, each as the boxes it covers (a match across a line break
/// covers two). Case is ignored and any white space matches any other, a line break too.
pub(crate) fn search_page(
    page: &PdfPage<'_>,
    index: usize,
    query: &str,
) -> Result<Vec<Vec<PageBox>>, PdfError> {
    let fail = |detail: String| PdfError::Text {
        page: u32::try_from(index + 1).unwrap_or(u32::MAX),
        detail,
    };
    let frame = frame(page, index)?;
    let text = page.text().map_err(|e| fail(e.to_string()))?;
    let mut chars = Vec::new();
    for c in text.chars().iter() {
        let ch = c.unicode_char().unwrap_or(' ');
        // generated breaks have no box: they still count as white space
        let rect = c.loose_bounds().ok().map(|r| frame.rect(index, &r));
        chars.push((ch, rect));
    }
    let letters: Vec<char> = chars.iter().map(|(c, _)| *c).collect();
    Ok(find_all(&letters, query)
        .into_iter()
        .map(|range| match_boxes(&chars[range]))
        .filter(|boxes| !boxes.is_empty())
        .collect())
}
