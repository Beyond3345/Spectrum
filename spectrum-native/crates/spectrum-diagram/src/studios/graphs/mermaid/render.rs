//! Draw Mermaid with the system CLI and rasterise its SVG with GPUI's resvg renderer.

use super::{ExportError, RASTER_SCALE, image_svg, png_size, png_to_pdf, svg_size};
use gpui_kit::{DevicePixels, RenderImage, Size, SvgRenderer, SvgSize};
use serde_json::Value;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock};

/// The files are kept in memory until the user exports or inserts a figure.
pub(crate) struct Picture {
    pub png: Vec<u8>,
    pub pdf: Result<Vec<u8>, ExportError>,
}

pub(crate) struct Raster {
    pub picture: Picture,
    pub image: Arc<RenderImage>,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum RenderError {
    #[error(
        "Install Mermaid CLI (npm install -g @mermaid-js/mermaid-cli), then restart Spectrum with mmdc on PATH or set SPECTRUM_MERMAID_CLI to its full path."
    )]
    MissingCli,
    #[error("Couldn’t run Mermaid CLI: {0}")]
    Io(#[from] io::Error),
    #[error("Mermaid CLI couldn’t render the diagram: {0}")]
    Cli(String),
    #[error("The Mermaid renderer returned an invalid SVG.")]
    Svg,
    #[error("The Mermaid diagram is too large to draw at export resolution.")]
    Size,
    #[error(transparent)]
    Export(#[from] ExportError),
}

/// Send only the diagram source and its settings to the renderer, in a per-job directory.
pub(crate) fn cli_svg(source: &str, config: &Value) -> Result<String, RenderError> {
    let cli = std::env::var_os("SPECTRUM_MERMAID_CLI");
    let default = if cfg!(windows) { "mmdc.cmd" } else { "mmdc" };
    run_cli(
        cli.as_deref().unwrap_or(OsStr::new(default)),
        source,
        config,
    )
}

fn run_cli(cli: &OsStr, source: &str, config: &Value) -> Result<String, RenderError> {
    let dir = RenderDir::new()?;
    fs::write(dir.0.join("diagram.mmd"), source)?;
    fs::write(dir.0.join("config.json"), config.to_string())?;
    let mut command = Command::new(cli);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let output = command
        .current_dir(&dir.0)
        .args([
            "-i",
            "diagram.mmd",
            "-o",
            "diagram.svg",
            "-c",
            "config.json",
        ])
        .output()
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => RenderError::MissingCli,
            _ => RenderError::Io(error),
        })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = if stderr.trim().is_empty() {
            output.status.to_string()
        } else {
            stderr.trim().chars().take(2000).collect()
        };
        return Err(RenderError::Cli(detail));
    }
    Ok(fs::read_to_string(dir.0.join("diagram.svg"))?)
}

struct RenderDir(PathBuf);

impl RenderDir {
    fn new() -> io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let builder = fs::DirBuilder::new();
        #[cfg(unix)]
        let builder = {
            use std::os::unix::fs::DirBuilderExt as _;
            let mut builder = builder;
            builder.mode(0o700);
            builder
        };
        loop {
            let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "spectrum-mermaid-{}-{sequence}",
                std::process::id()
            ));
            match builder.create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
    }
}

impl Drop for RenderDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Raster {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "raster dimensions are checked against the resvg limit and page points fit in f32"
    )]
    pub fn from_svg(svg: &str) -> Result<Self, RenderError> {
        static RENDERER: LazyLock<SvgRenderer> = LazyLock::new(|| SvgRenderer::new(Arc::new(())));

        let (width, height) = svg_size(svg);
        let pixels = |value: f64| {
            let size = (value * RASTER_SCALE).ceil();
            if !(1.0..=8192.0).contains(&size) {
                return Err(RenderError::Size);
            }
            Ok(DevicePixels(size as i32))
        };
        let size = SvgSize::ExactSize(Size::new(pixels(width)?, pixels(height)?));
        let svg = image_svg(svg).ok_or(RenderError::Svg)?;
        let svg = RENDERER
            .parse_svg(svg.as_bytes())
            .map_err(|_| RenderError::Svg)?;
        let image = RENDERER
            .render_parsed(&svg, size)
            .map_err(|_| RenderError::Svg)?;

        let mut rgb = Vec::new();
        for &[b, g, r, alpha] in image.as_bytes(0).ok_or(RenderError::Svg)?.as_chunks().0 {
            // GPUI returns straight BGRA. Composite it onto white as the 2.8 export does.
            let a = u16::from(alpha);
            let over_white = |c: u8| ((u16::from(c) * a + 255 * (255 - a) + 127) / 255) as u8;
            rgb.extend([over_white(r), over_white(g), over_white(b)]);
        }
        let size = image.size(0);
        let mut png = Vec::new();
        image::write_buffer_with_format(
            &mut io::Cursor::new(&mut png),
            &rgb,
            size.width.into(),
            size.height.into(),
            image::ExtendedColorType::Rgb8,
            image::ImageFormat::Png,
        )
        .map_err(ExportError::png)?;
        let (width, height) = png_size(&png)?;
        let points = |pixels: u32| (f64::from(pixels) / RASTER_SCALE * 72. / 96.) as f32;
        let pdf = png_to_pdf(&png, RASTER_SCALE);

        Ok(Self {
            picture: Picture { png, pdf },
            image,
            width: points(width),
            height: points(height),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_cli_has_install_and_configuration_instructions() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("not-installed");
        let error = run_cli(
            missing.as_os_str(),
            "flowchart LR",
            &super::super::config(false),
        )
        .err()
        .unwrap();
        assert!(matches!(error, RenderError::MissingCli));
        let message = error.to_string();
        assert!(message.contains("@mermaid-js/mermaid-cli"));
        assert!(message.contains("SPECTRUM_MERMAID_CLI"));
    }

    #[test]
    fn svg_raster_preserves_colours_and_sizes_pdf_at_css_resolution() {
        let picture = Raster::from_svg(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 8" style="max-width: 100%">
                <rect width="6" height="8" fill="red"/>
            </svg>"#,
        )
        .unwrap();
        let png = image::load_from_memory(&picture.picture.png)
            .unwrap()
            .to_rgb8();
        assert_eq!(png.dimensions(), (36, 24));
        assert_eq!(png.get_pixel(0, 0).0, [255, 0, 0]);
        assert_eq!(png.get_pixel(35, 23).0, [255, 255, 255]);
        assert!(
            String::from_utf8_lossy(&picture.picture.pdf.unwrap()).contains("/MediaBox [0 0 9 6]")
        );
        assert!(matches!(Raster::from_svg("invalid"), Err(RenderError::Svg)));
    }

    #[cfg(unix)]
    #[test]
    fn cli_receives_the_source_and_strict_configuration_in_a_temporary_directory() {
        use std::os::unix::fs::PermissionsExt as _;

        let dir = tempfile::tempdir().unwrap();
        let cli = dir.path().join("fake-mmdc");
        let script = r#"#!/bin/sh
set -e
grep -q 'A --> B' "$2"
grep -q '"securityLevel":"strict"' "$6"
printf '<svg>test</svg>' > "$4"
"#;
        fs::write(&cli, script).unwrap();
        fs::set_permissions(&cli, fs::Permissions::from_mode(0o700)).unwrap();
        let config = super::super::applied(false, "%%{init: {\"securityLevel\":\"loose\"}}%%");
        let svg = run_cli(cli.as_os_str(), "flowchart LR\n  A --> B", &config).unwrap();
        assert_eq!(svg, "<svg>test</svg>");
    }
}
