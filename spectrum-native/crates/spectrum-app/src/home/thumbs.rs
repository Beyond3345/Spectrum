//! Projects' thumbnails: the first page of the last PDF, kept as 2.8 keeps it
//! (`DATA_DIR/cache/<id>/thumbnail.png`, so either version shows the other's), drawn with spectrum-pdf's
//! PDFium thread when the PDF is newer than the PNG. Runs on the background executor.

use gpui_kit::RenderImage;
use spectrum_core::AppPaths;
use spectrum_core::project::{thumbnail_file, thumbnail_target};
use spectrum_pdf::{PageColour, PdfEngine, PixelRect, RenderRequest, page_pixels};
use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

use super::ProjectCard;

/// Thumbnails are drawn this many pixels wide (2.8's card thumbnail at 2×).
const WIDTH: f32 = 360.;

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// RGBA (or BGRA) bytes with red and blue swapped.
fn swap_red_blue(mut pixels: Vec<u8>) -> Vec<u8> {
    for px in pixels.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    pixels
}

fn frame(width: u32, height: u32, bgra: Vec<u8>) -> Option<Arc<RenderImage>> {
    let buffer = image::RgbaImage::from_raw(width, height, bgra)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}

fn from_png(file: &Path) -> Option<Arc<RenderImage>> {
    let decoded = image::open(file).ok()?.to_rgba8();
    let (w, h) = decoded.dimensions();
    frame(w, h, swap_red_blue(decoded.into_raw()))
}

async fn from_pdf(engine: &PdfEngine, pdf: &Path, save_to: &Path) -> Option<Arc<RenderImage>> {
    let doc = engine.open(pdf).await.ok()?;
    let size = *doc.pages.first()?;
    let scale = WIDTH / size.width.max(1.);
    let (width, height) = page_pixels(size, scale);
    let rendered = engine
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
    let bitmap = rendered.ok()?.into_iter().next()?;
    let (w, h) = (bitmap.rect.width, bitmap.rect.height);
    if let Some(png) = image::RgbaImage::from_raw(w, h, swap_red_blue(bitmap.bgra.clone())) {
        if let Some(dir) = save_to.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(err) = png.save_with_format(save_to, image::ImageFormat::Png) {
            tracing::warn!(%err, "couldn't keep a project's thumbnail");
        }
    }
    frame(w, h, bitmap.bgra)
}

/// The thumbnail of each project that has one (by id), drawing the ones whose PDF is newer.
pub async fn load_thumbnails(
    paths: AppPaths,
    projects: Vec<ProjectCard>,
) -> Vec<(String, Arc<RenderImage>)> {
    // PDFium starts only when a PDF needs drawing, not for every Projects Home
    let mut engine = None;
    let mut out = Vec::new();
    for p in projects.iter().filter(|p| !p.missing) {
        let png = thumbnail_file(&paths, &p.path, &p.id);
        let pdf = p.pdf();
        let stale = match (&png, &pdf) {
            (Some(png), Some(pdf)) => modified(pdf) > modified(png),
            (None, Some(_)) => true,
            _ => false,
        };
        let image = match pdf.filter(|_| stale) {
            Some(pdf) => match engine.get_or_insert_with(|| PdfEngine::shared().ok()) {
                Some(engine) => from_pdf(engine, &pdf, &thumbnail_target(&paths, &p.id)).await,
                None => None,
            },
            None => None,
        }
        .or_else(|| png.as_deref().and_then(from_png));
        if let Some(image) = image {
            out.push((p.id.clone(), image));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_kept_png() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("t.png");
        image::RgbaImage::from_pixel(4, 6, image::Rgba([10, 20, 30, 255]))
            .save(&file)
            .unwrap();
        assert!(from_png(&file).is_some());
        assert_eq!(swap_red_blue(vec![1, 2, 3, 4]), [3, 2, 1, 4]);
    }
}
