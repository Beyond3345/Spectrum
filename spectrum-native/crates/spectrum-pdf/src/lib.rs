//! PDFium viewer, tile cache, SyncTeX overlays and notes.
//!
//! Session 4a: the PDFium thread ([`PdfEngine`]), page colours ([`PageColour`]), the byte-bounded
//! [`cache::TileCache`], the column [`layout`] and the [`PdfPanel`] view. Session 4b: a page's
//! text as lines ([`text`]), the double-click a SyncTeX jump starts from and the pulse that marks
//! where a source line landed. Selection, links, search and notes are session 4c's.

// pixel and point geometry: sizes are far inside f32's exact range and never negative
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]

pub mod cache;
mod colour;
mod engine;
mod facts;
mod frame;
pub mod layout;
mod nav;
mod presentation;
pub mod select;
pub mod text;
mod vectors;
mod view;

pub use colour::PageColour;
pub use engine::{
    Bitmap, DocId, PageSize, PdfDoc, PdfEngine, PdfError, PixelRect, RenderRequest, candidates,
    find_library, page_pixels,
};
pub use facts::{FontFacts, PageFacts, PdfFacts};
pub use frame::PageFrame;
pub use layout::Zoom;
pub use nav::{LinkTarget, MAX_MATCHES, OutlineEntry, PdfLink, PdfTarget};
pub use presentation::PresentationView;
pub use text::{PageBox, TextLine};
pub use vectors::{PageMark, PagePath, PageVectors, PageWord, PathStep, PathStroke, Rgba};
pub use view::{
    Accessory, CloseFind, Copy, Find, FirstPage, FitPage, FitWidth, LastPage, NextPage, NoteMark,
    PdfPanel, PdfPanelEvent, PreviousPage, SelectAll, SidebarTab, ZoomIn, ZoomOut, bind_keys,
    drop_textures,
};
