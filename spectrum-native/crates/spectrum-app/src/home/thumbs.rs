//! Projects' thumbnails: the first page of the last PDF, kept as 2.8 keeps it
//! (`DATA_DIR/cache/<id>/thumbnail.png`, so either version shows the other's), drawn with spectrum-pdf's
//! PDFium thread when the PDF is newer than the PNG. Runs on the background executor.

use gpui_kit::{App, Global, RenderImage};
use spectrum_core::AppPaths;
use spectrum_core::project::{thumbnail_file, thumbnail_target};
use spectrum_pdf::{PageColour, PdfEngine, PixelRect, RenderRequest, page_pixels};
use std::collections::HashMap;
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

/// A project's picture, and when the PNG it came from was written.
#[derive(Clone)]
pub struct Thumb {
    pub image: Arc<RenderImage>,
    from: Option<SystemTime>,
}

/// The thumbnails shown, by project id: the app's, not Home's, which is made afresh on each visit.
#[derive(Default)]
struct Thumbs(HashMap<String, Thumb>);

impl Global for Thumbs {}

pub(super) fn shown(cx: &App) -> HashMap<String, Thumb> {
    cx.try_global::<Thumbs>()
        .map(|t| t.0.clone())
        .unwrap_or_default()
}

pub(super) fn of(id: &str, cx: &App) -> Option<Arc<RenderImage>> {
    Some(cx.try_global::<Thumbs>()?.0.get(id)?.image.clone())
}

/// Shows `thumbs`, and frees the textures of the ones they replace, which GPUI leaves to the app.
pub(super) fn show(thumbs: HashMap<String, Thumb>, cx: &mut App) {
    let now = cx.default_global::<Thumbs>();
    let old = std::mem::replace(&mut now.0, thumbs);
    let gone = old
        .into_iter()
        .filter(|(id, was)| {
            let kept = now.0.get(id);
            kept.is_none_or(|kept| !Arc::ptr_eq(&kept.image, &was.image))
        })
        .map(|(_, was)| was.image)
        .collect();
    spectrum_pdf::drop_textures(gone, cx);
}

/// The thumbnail of each project that has one (by id), drawing the ones whose PDF is newer. One in
/// `shown` whose PNG is still the same is kept as it is: a new picture is another texture on the GPU.
pub async fn load_thumbnails(
    paths: AppPaths,
    projects: Vec<ProjectCard>,
    shown: HashMap<String, Thumb>,
) -> HashMap<String, Thumb> {
    // PDFium starts only when a PDF needs drawing, not for every Projects Home
    let mut engine = None;
    let mut out = HashMap::new();
    for p in projects.iter().filter(|p| !p.missing) {
        let png = thumbnail_file(&paths, &p.path, &p.id);
        let pdf = p.pdf();
        let stale = match (&png, &pdf) {
            (Some(png), Some(pdf)) => modified(pdf) > modified(png),
            (None, Some(_)) => true,
            _ => false,
        };
        let from = png.as_deref().and_then(modified);
        let same = shown
            .get(&p.id)
            .filter(|t| t.from == from && from.is_some());
        if let Some(thumb) = same.filter(|_| !stale) {
            out.insert(p.id.clone(), thumb.clone());
            continue;
        }
        let image = match pdf.filter(|_| stale) {
            Some(pdf) => match engine.get_or_insert_with(|| PdfEngine::shared().ok()) {
                Some(engine) => from_pdf(engine, &pdf, &thumbnail_target(&paths, &p.id)).await,
                None => None,
            },
            None => None,
        }
        .or_else(|| png.as_deref().and_then(from_png));
        if let Some(image) = image {
            // drawn just now: the file it was kept in is newer than the one looked at above
            let from = thumbnail_file(&paths, &p.path, &p.id).and_then(|png| modified(&png));
            out.insert(p.id.clone(), Thumb { image, from });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::projects::{Kind, load_projects};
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

    /// settings-05: a project card with a kept PNG, read twice, then with the PNG drawn again.
    #[test]
    fn a_picture_is_read_again_only_when_its_png_changes() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::new(
            dir.path().join("d"),
            dir.path().join("l"),
            dir.path().join("S"),
        );
        let (root, meta) =
            super::super::sheets::blank_project(&paths, &paths.projects_dir, "Notes", Kind::Typst)
                .unwrap();
        let png = thumbnail_target(&paths, &meta.id);
        std::fs::create_dir_all(png.parent().unwrap()).unwrap();
        let picture = image::RgbaImage::from_pixel(4, 6, image::Rgba([10, 20, 30, 255]));
        picture.save(&png).unwrap();
        let read = |shown| {
            let projects = load_projects(&paths).unwrap();
            futures::executor::block_on(load_thumbnails(paths.clone(), projects, shown))
        };
        let first = read(HashMap::new());
        let again = read(first.clone());
        assert!(Arc::ptr_eq(&first[&meta.id].image, &again[&meta.id].image));
        picture.save(&png).unwrap();
        let later = SystemTime::now() + std::time::Duration::from_mins(1);
        std::fs::File::options()
            .write(true)
            .open(&png)
            .unwrap()
            .set_modified(later)
            .unwrap();
        let changed = read(first.clone());
        assert!(!Arc::ptr_eq(
            &first[&meta.id].image,
            &changed[&meta.id].image
        ));
        assert!(root.is_dir());
    }
}
