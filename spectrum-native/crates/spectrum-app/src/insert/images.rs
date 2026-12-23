//! Images on their way into `figures/` (2.8.1's `drawAs` and `load` in `FloatsTab.tsx`): PNG,
//! JPEG, PDF and EPS go in as they are; HEIC photos become JPEG, and GIF, WebP, BMP, TIFF and SVG
//! PNG, which pdfLaTeX reads. A JPEG turned by its EXIF tag is turned upright. Blocking: call it on
//! the background executor.

use super::model::{FigureKind, ext_of, figure_kind, jpeg_orientation, safe_file_name};
use spectrum_i18n::research::Key as R;
use spectrum_i18n::{Locale, Message as _};
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

/// An image read and made ready for LaTeX, not saved yet.
#[derive(Debug)]
pub(crate) struct NewImage {
    /// The file name it will be saved under in `figures/` (before a clash adds `-2`).
    pub name: String,
    /// Shared: the panel asks for its insertion at every redraw, and a photo is megabytes.
    pub bytes: Arc<[u8]>,
    /// What was done to it, for the tool to say.
    pub note: String,
    /// Drawn in its tile; PDF and EPS have none.
    pub preview: Option<Arc<gpui_kit::Image>>,
}

/// Vector art is drawn this many pixels along its longer side, to stay sharp in print.
const SVG_PIXELS: f32 = 2400.;
const JPEG_QUALITY: u8 = 92;

fn png(image: &image::DynamicImage) -> Result<Vec<u8>, String> {
    let mut out = Cursor::new(Vec::new());
    image
        .write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

fn jpeg(image: &image::DynamicImage) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY)
        .encode_image(&image.to_rgb8())
        .map_err(|e| e.to_string())?;
    Ok(out)
}

fn svg_to_png(bytes: &[u8]) -> Result<Vec<u8>, String> {
    use resvg::{tiny_skia, usvg};
    let mut options = usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
    let tree = usvg::Tree::from_data(bytes, &options).map_err(|e| e.to_string())?;
    let size = tree.size();
    let scale = (SVG_PIXELS / size.width().max(size.height())).max(1.);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a few thousand pixels"
    )]
    let (w, h) = (
        (size.width() * scale).round().max(1.) as u32,
        (size.height() * scale).round().max(1.) as u32,
    );
    let mut pixmap = tiny_skia::Pixmap::new(w, h).ok_or("The image has no size.")?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    pixmap.encode_png().map_err(|e| e.to_string())
}

/// A HEIC photo as JPEG: macOS reads HEIC with `sips`; Windows has no reader Spectrum can use.
#[cfg(target_os = "macos")]
fn heic_to_jpeg(bytes: &[u8]) -> Result<Vec<u8>, String> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    // a folder each: several pictures are read at once
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "spectrum-heic-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let (input, output) = (dir.join("in.heic"), dir.join("out.jpg"));
    std::fs::write(&input, bytes).map_err(|e| e.to_string())?;
    let ran = std::process::Command::new("/usr/bin/sips")
        .args(["-s", "format", "jpeg", "-s", "formatOptions", "92"])
        .arg(&input)
        .arg("--out")
        .arg(&output)
        .output();
    let read = std::fs::read(&output);
    let _ = std::fs::remove_dir_all(&dir);
    match ran {
        Ok(r) if r.status.success() => read.map_err(|e| e.to_string()),
        _ => Err("sips couldn't read it".into()),
    }
}

#[cfg(not(target_os = "macos"))]
fn heic_to_jpeg(_: &[u8]) -> Result<Vec<u8>, String> {
    Err("HEIC can't be read here".into())
}

/// The bytes of an image called `name` as LaTeX can read them. `main_dir` is the main file's
/// folder (an EPS in `figures/` won't compile from elsewhere); `locale`, the words' language.
pub(crate) fn prepare(
    name: &str,
    bytes: Vec<u8>,
    main_dir: &str,
    locale: Locale,
) -> Result<NewImage, String> {
    let said = |named: R, unnamed: R| {
        if name.is_empty() {
            unnamed.text(locale).to_owned()
        } else {
            named.fill(locale, &[("name", &name)])
        }
    };
    let fail = || said(R::FigureImageUnreadable, R::FigureImageUnreadableUnnamed);
    let Some(kind) = figure_kind(name) else {
        return Err(said(R::FigureNotImage, R::FigureNotImageUnnamed));
    };
    let original = ext_of(name);
    let is_jpeg = matches!(original.as_str(), "jpg" | "jpeg");
    // photos stay JPEG: as PNG they'd be many times the size, and slow every compile
    let photo = is_jpeg || matches!(original.as_str(), "heic" | "heif");
    let turn = if is_jpeg {
        jpeg_orientation(&bytes[..bytes.len().min(65_536)])
    } else {
        1
    };
    let convert = kind == FigureKind::Convert || turn > 1;
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("image");
    let (out, ext) = if !convert {
        (bytes, original.clone())
    } else if original == "svg" {
        (svg_to_png(&bytes).map_err(|_| fail())?, "png".into())
    } else if matches!(original.as_str(), "heic" | "heif") {
        (heic_to_jpeg(&bytes).map_err(|_| fail())?, "jpg".into())
    } else {
        let mut image = image::load_from_memory(&bytes).map_err(|_| fail())?;
        if turn > 1
            && let Some(o) =
                image::metadata::Orientation::from_exif(u8::try_from(turn).unwrap_or(1))
        {
            image.apply_orientation(o);
        }
        if photo {
            (jpeg(&image).map_err(|_| fail())?, "jpg".into())
        } else {
            (png(&image).map_err(|_| fail())?, "png".into())
        }
    };
    let from = original.to_uppercase();
    let note = if turn > 1 {
        R::FigureTurnedUpright.text(locale).to_owned()
    } else if convert {
        let format = if photo { "JPEG" } else { "PNG" };
        if from.is_empty() {
            R::FigureConverted.fill(locale, &[("format", &format)])
        } else {
            R::FigureConvertedFrom.fill(locale, &[("from", &from), ("format", &format)])
        }
    } else if ext == "eps" {
        if main_dir.is_empty() {
            R::FigureEps.text(locale).to_owned()
        } else {
            R::FigureEpsDir.fill(locale, &[("dir", &main_dir)])
        }
    } else {
        String::new()
    };
    let preview = match ext.as_str() {
        "png" => Some(gpui_kit::ImageFormat::Png),
        "jpg" | "jpeg" => Some(gpui_kit::ImageFormat::Jpeg),
        _ => None,
    }
    .map(|format| Arc::new(gpui_kit::Image::from_bytes(format, out.clone())));
    Ok(NewImage {
        name: safe_file_name(stem, &ext),
        bytes: out.into(),
        note,
        preview,
    })
}

/// A file dropped or chosen.
pub(crate) fn read_file(path: &Path, main_dir: &str, locale: Locale) -> Result<NewImage, String> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let bytes =
        std::fs::read(path).map_err(|_| R::FigureCouldntRead.fill(locale, &[("name", &name)]))?;
    prepare(&name, bytes, main_dir, locale)
}

/// A pasted picture (a screenshot): named `pasted.<its format>`.
pub(crate) fn from_clipboard(
    image: &gpui_kit::Image,
    main_dir: &str,
    locale: Locale,
) -> Result<NewImage, String> {
    use gpui_kit::ImageFormat as F;
    let ext = match image.format {
        F::Jpeg => "jpg",
        F::Webp => "webp",
        F::Gif => "gif",
        F::Svg => "svg",
        F::Bmp => "bmp",
        F::Tiff => "tiff",
        // PNG, and what LaTeX can't read anyway
        _ => "png",
    };
    prepare(
        &format!("pasted.{ext}"),
        image.bytes.clone(),
        main_dir,
        locale,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encoded(format: image::ImageFormat) -> Vec<u8> {
        let image = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            3,
            2,
            image::Rgba([200, 10, 10, 255]),
        ));
        let mut out = Cursor::new(Vec::new());
        image.write_to(&mut out, format).unwrap();
        out.into_inner()
    }

    #[test]
    fn png_goes_in_as_it_is() {
        let bytes = encoded(image::ImageFormat::Png);
        let got = prepare("My Plot.png", bytes.clone(), "", Locale::EnAu).unwrap();
        assert_eq!(
            (got.name.as_str(), got.bytes, got.note.as_str()),
            ("My-Plot.png", bytes.into(), "")
        );
        assert!(got.preview.is_some());
    }

    #[test]
    fn webp_gif_bmp_and_svg_become_png() {
        for (name, format) in [
            ("a.gif", image::ImageFormat::Gif),
            ("b.bmp", image::ImageFormat::Bmp),
            ("c.tiff", image::ImageFormat::Tiff),
        ] {
            let got = prepare(name, encoded(format), "", Locale::EnAu).unwrap();
            assert_eq!(ext_of(&got.name), "png", "{name}");
            assert!(
                image::load_from_memory_with_format(&got.bytes, image::ImageFormat::Png).is_ok()
            );
            assert!(got.note.starts_with("Converted from"));
        }
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="red"/></svg>"#;
        let got = prepare("logo.svg", svg.to_vec(), "", Locale::EnAu).unwrap();
        let png = image::load_from_memory(&got.bytes).unwrap();
        assert_eq!((png.width(), png.height()), (2400, 1200));
    }

    #[test]
    fn eps_and_strangers() {
        let got = prepare("old.eps", b"%!PS".to_vec(), "paper", Locale::EnAu).unwrap();
        assert!(got.note.contains("paper/"));
        assert!(
            prepare("notes.txt", Vec::new(), "", Locale::EnAu)
                .unwrap_err()
                .contains("isn’t an image")
        );
        assert!(
            prepare("broken.webp", vec![1, 2, 3], "", Locale::EnAu)
                .unwrap_err()
                .starts_with("Couldn’t read broken.webp")
        );
    }
}
