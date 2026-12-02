//! The compiled preview (2.8's `Preview.tsx` and the compile half of `ComposerApp.tsx`): what the
//! composer asks of a compiler, what it hears back, and the picture drawn from the PDF.
//!
//! The app provides a [`PreviewCompiler`] for TeX and Typst and can supply a Mermaid SVG renderer.
//! Mermaid otherwise uses the system CLI and rasterises its SVG off the UI thread.

use crate::i18n::{t, tf};
use spectrum_ui::i18n::diagram::Key;
use crate::format::DiagramLanguage;
use crate::studio::Sheet;
use crate::studios::graphs::mermaid::{self, Picture, Raster};
use futures::future::BoxFuture;
use gpui_kit::{BackgroundExecutor, RenderImage};
use spectrum_pdf::{PageColour, PdfEngine, PixelRect, RenderRequest, page_pixels};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// One compile of a diagram file, already saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewJob {
    /// The project's folder.
    pub root: PathBuf,
    /// The diagram file in it, with `/` between folders: the compile's main file.
    pub rel: String,
    pub language: DiagramLanguage,
    /// The Typst version the file's import line was written for; empty for the built-in.
    pub typst_version: String,
}

/// An error at a line of the diagram file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewError {
    /// 1-based, when the compiler said.
    pub line: Option<usize>,
    pub message: String,
}

/// What a compile came to. TeX carries on past most errors, so a PDF can come with some.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PreviewOutcome {
    pub pdf: Option<PathBuf>,
    pub errors: Vec<PreviewError>,
    pub log: String,
    /// Why there is no PDF, when the errors don't say.
    pub failure: Option<String>,
    /// A newer compile stopped this one: nothing to show.
    pub stopped: bool,
}

/// What a [`Sheet`]'s compile came to. TeX carries on past a part's error, so a PDF with errors
/// is still an answer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SheetOutcome {
    pub pdf: Option<PathBuf>,
    /// TeX's log, with the lines the sheet's `\typeout`s wrote.
    pub log: String,
    /// Why there is no PDF (user copy).
    pub failure: Option<String>,
}

/// Compiles a diagram file off the UI thread. A new job stops the one before it.
pub trait PreviewCompiler: Send + Sync {
    fn compile(&self, job: PreviewJob) -> BoxFuture<'static, PreviewOutcome>;

    /// Optionally render Mermaid source to SVG with the supplied Mermaid configuration.
    /// The future must render off the UI thread. Returning `None` lets the composer use Mermaid CLI.
    fn render_mermaid(
        &self,
        _source: String,
        _config: serde_json::Value,
    ) -> Option<BoxFuture<'static, Result<String, String>>> {
        None
    }

    /// Stops the compile running, if any (the diagram was deleted, the window closed).
    fn stop(&self) {}

    /// Compiles a studio's sheet. It neither stops nor is stopped by [`Self::compile`], and
    /// several may run at once.
    fn draw_sheet(&self, _sheet: Sheet) -> BoxFuture<'static, SheetOutcome> {
        Box::pin(async {
            SheetOutcome {
                failure: Some(t(Key::SymbolsNeedTex).into()),
                ..SheetOutcome::default()
            }
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PreviewStatus {
    #[default]
    Idle,
    Compiling,
    Ok,
    Failed,
}

/// The page drawn, and its size in points.
#[derive(Clone)]
pub(crate) struct Page {
    pub image: Arc<RenderImage>,
    pub width: f32,
    pub height: f32,
}

/// The preview as the pane shows it. The last good picture stays while a new compile runs.
#[derive(Clone, Default)]
pub(crate) struct Preview {
    pub status: PreviewStatus,
    pub page: Option<Page>,
    pub pdf: Option<PathBuf>,
    pub mermaid: Option<Arc<Picture>>,
    pub errors: Vec<PreviewError>,
    pub log: String,
    pub failure: Option<String>,
    /// The file text the picture was compiled from: anything else and it is stale.
    pub source: Option<String>,
}

impl Preview {
    /// Something went wrong that the pane should say: no PDF, or a PDF with errors.
    pub fn troubled(&self) -> bool {
        self.status == PreviewStatus::Failed
            || (self.status == PreviewStatus::Ok && !self.errors.is_empty())
    }

    /// The status line beside the pane's title.
    pub fn status_line(&self, stale: bool) -> Option<String> {
        match self.status {
            PreviewStatus::Compiling => Some(t(Key::Compiling).into()),
            PreviewStatus::Failed => Some(t(Key::CouldntCompile).into()),
            PreviewStatus::Ok if self.errors.len() == 1 => Some(t(Key::CompiledWithError).into()),
            PreviewStatus::Ok if !self.errors.is_empty() => {
                Some(tf(Key::CompiledWithErrors, &[("n", &self.errors.len())]))
            }
            PreviewStatus::Ok if stale => Some(t(Key::SourceChanged).into()),
            _ => None,
        }
    }

    /// Whether Export has a picture of the diagram as it is now.
    pub fn exportable(&self, current: &str) -> bool {
        self.status == PreviewStatus::Ok
            && self.has_picture()
            && self.source.as_deref() == Some(current)
    }

    pub fn has_picture(&self) -> bool {
        self.pdf.is_some() || self.mermaid.is_some()
    }

    pub fn take_mermaid(&mut self, result: Result<Raster, String>, source: String) {
        self.errors.clear();
        self.log.clear();
        match result {
            Ok(raster) => {
                self.status = PreviewStatus::Ok;
                self.failure = None;
                self.source = Some(source);
                self.page = Some(Page {
                    image: raster.image,
                    width: raster.width,
                    height: raster.height,
                });
                self.mermaid = Some(Arc::new(raster.picture));
            }
            Err(why) => {
                self.status = PreviewStatus::Failed;
                self.failure = Some(why);
            }
        }
    }

    /// A compile's outcome taken in; `source` is the file text it compiled.
    pub fn take(&mut self, outcome: PreviewOutcome, source: String) {
        self.errors = outcome.errors;
        self.log = outcome.log;
        self.failure = outcome.failure;
        if outcome.pdf.is_some() {
            self.status = PreviewStatus::Ok;
            self.pdf = outcome.pdf;
            self.source = Some(source);
        } else {
            self.status = PreviewStatus::Failed;
        }
    }
}

/// The host renderer or Mermaid CLI draws an SVG, then resvg makes the preview and exports.
pub(crate) async fn draw_mermaid(
    compiler: &dyn PreviewCompiler,
    source: String,
    dark: bool,
    background: &BackgroundExecutor,
) -> Result<Raster, String> {
    let config = mermaid::applied(dark, &source);
    let injected = match compiler.render_mermaid(source.clone(), config.clone()) {
        Some(rendering) => Some(rendering.await?),
        None => None,
    };
    background
        .spawn(async move {
            let svg = match injected {
                Some(svg) => svg,
                None => mermaid::cli_svg(&source, &config).map_err(|e| e.to_string())?,
            };
            Raster::from_svg(&svg).map_err(|e| e.to_string())
        })
        .await
}

/// The scale Export PNG draws at: four times the page's size in points, about 290 dpi (2.8's).
pub(crate) const EXPORT_SCALE: f32 = 4.;

/// Page 1 of `pdf` on white at `scale` pixels per point: its BGRA pixels and size.
async fn first_page(pdf: &Path, scale: f32) -> Result<(u32, u32, Vec<u8>, (f32, f32)), String> {
    let engine = PdfEngine::shared().map_err(|e| e.to_string())?;
    let doc = engine.open(pdf).await.map_err(|e| e.to_string())?;
    let Some(&size) = doc.pages.first() else {
        engine.close(doc.id);
        return Err(t(Key::NoPage).into());
    };
    let (width, height) = page_pixels(size, scale);
    let drawn = engine
        .render(RenderRequest {
            doc: doc.id,
            page: 0,
            scale,
            colour: PageColour::White,
            rects: vec![PixelRect {
                x: 0,
                y: 0,
                width,
                height,
            }],
        })
        .await;
    engine.close(doc.id);
    let bitmap = drawn
        .map_err(|e| e.to_string())?
        .into_iter()
        .next()
        .ok_or(t(Key::DrewNothing))?;
    Ok((
        bitmap.rect.width,
        bitmap.rect.height,
        bitmap.bgra,
        (size.width, size.height),
    ))
}

/// The preview's picture: page 1 at `scale` pixels per point.
pub(crate) async fn draw_page(pdf: &Path, scale: f32) -> Result<Page, String> {
    let (width, height, bgra, points) = first_page(pdf, scale).await?;
    let buffer =
        image::RgbaImage::from_raw(width, height, bgra).ok_or(t(Key::PreviewNotDrawn))?;
    Ok(Page {
        image: Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])),
        width: points.0,
        height: points.1,
    })
}

/// Page 1 as a PNG file's bytes, for Export › PNG image.
pub(crate) async fn page_png(pdf: &Path) -> Result<Vec<u8>, String> {
    let (width, height, mut pixels, _) = first_page(pdf, EXPORT_SCALE).await?;
    for px in pixels.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    let buffer =
        image::RgbaImage::from_raw(width, height, pixels).ok_or(t(Key::PageNotDrawn))?;
    let mut png = std::io::Cursor::new(Vec::new());
    buffer
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(png.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_good_picture_stays_through_a_failed_compile() {
        let mut preview = Preview::default();
        assert_eq!(preview.status_line(false), None);
        preview.take(
            PreviewOutcome {
                pdf: Some("a.pdf".into()),
                ..PreviewOutcome::default()
            },
            "one".into(),
        );
        assert!(preview.exportable("one") && !preview.exportable("two"));
        assert_eq!(preview.status_line(true).as_deref(), Some("Source changed"));
        preview.take(
            PreviewOutcome {
                errors: vec![PreviewError {
                    line: Some(7),
                    message: "Undefined control sequence.".into(),
                }],
                ..PreviewOutcome::default()
            },
            "two".into(),
        );
        assert!(preview.troubled() && !preview.exportable("two"));
        assert_eq!(
            preview.pdf.as_deref(),
            Some(Path::new("a.pdf")),
            "the old picture stays"
        );
        assert_eq!(preview.source.as_deref(), Some("one"));
        assert_eq!(
            preview.status_line(false).as_deref(),
            Some("Couldn’t compile")
        );
        // TeX carries on past most errors
        preview.take(
            PreviewOutcome {
                pdf: Some("b.pdf".into()),
                errors: vec![
                    PreviewError {
                        line: None,
                        message: "x".into()
                    };
                    2
                ],
                ..PreviewOutcome::default()
            },
            "three".into(),
        );
        assert_eq!(
            preview.status_line(false).as_deref(),
            Some("Compiled with 2 errors")
        );
        assert!(preview.troubled());
    }
}
