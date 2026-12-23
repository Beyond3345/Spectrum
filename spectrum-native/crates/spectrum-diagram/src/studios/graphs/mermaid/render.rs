//! Draw Mermaid with the system CLI and rasterise its SVG with GPUI's resvg renderer.

use super::{ExportError, RASTER_SCALE, image_svg, png_size, png_to_pdf, svg_size};
use gpui_kit::{DevicePixels, RenderImage, Size, SvgRenderer, SvgSize};
use serde_json::Value;
use spectrum_core::{notice_fill, notice_text};
use spectrum_ui::i18n::diagram::graphs::Key as K;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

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

/// Why a diagram couldn't be drawn, in the UI's language; what the CLI says stays as it said it.
#[derive(Debug, thiserror::Error)]
pub(crate) enum RenderError {
    #[error("{}", notice_text(K::MermaidNoCli))]
    MissingCli,
    #[error("{}", notice_fill(K::MermaidNotRun, &[("why", .0)]))]
    Io(#[from] io::Error),
    #[error("{}", notice_fill(K::MermaidCliSaid, &[("why", .0)]))]
    Cli(String),
    #[error("{}", notice_fill(K::MermaidTimedOut, &[("seconds", .0)]))]
    TimedOut(u64),
    #[error("{}", notice_text(K::MermaidBadSvg))]
    Svg,
    #[error("{}", notice_text(K::MermaidTooLarge))]
    Size,
    #[error(transparent)]
    Export(#[from] ExportError),
}

/// How long one picture may take: Mermaid CLI starts a browser, which can hang.
const LIMIT: Duration = Duration::from_secs(60);

/// Send only the diagram source and its settings to the renderer, in a per-job directory. The CLI is
/// looked for where every other tool is, as an app opened from Finder has none of the shell's PATH.
pub(crate) fn cli_svg(source: &str, config: &Value) -> Result<String, RenderError> {
    static PATH: LazyLock<OsString> = LazyLock::new(spectrum_compile::system_search_path);
    let cli = std::env::var_os("SPECTRUM_MERMAID_CLI").unwrap_or_else(|| "mmdc".into());
    run_cli(&cli, &PATH, LIMIT, source, config)
}

fn run_cli(
    cli: &OsStr,
    path: &OsStr,
    limit: Duration,
    source: &str,
    config: &Value,
) -> Result<String, RenderError> {
    let cli = if Path::new(cli).components().count() > 1 {
        PathBuf::from(cli)
    } else {
        spectrum_compile::find_executable(&cli.to_string_lossy(), path)
            .ok_or(RenderError::MissingCli)?
    };
    let dir = RenderDir::new()?;
    fs::write(dir.0.join("diagram.mmd"), source)?;
    fs::write(dir.0.join("config.json"), config.to_string())?;
    let mut command = Command::new(cli);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        command.process_group(0);
    }
    // to a file, as a browser left running would hold a pipe open
    let said = dir.0.join("stderr.txt");
    let mut child = command
        .current_dir(&dir.0)
        // the CLI is a script `node` runs, found the same way
        .env("PATH", path)
        .args([
            "-i",
            "diagram.mmd",
            "-o",
            "diagram.svg",
            "-c",
            "config.json",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(fs::File::create(&said)?)
        .spawn()
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => RenderError::MissingCli,
            _ => RenderError::Io(error),
        })?;
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if started.elapsed() > limit {
            spectrum_compile::kill_group(child.id());
            child.wait()?;
            return Err(RenderError::TimedOut(limit.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    if !status.success() {
        let stderr = fs::read(&said)?;
        let stderr = String::from_utf8_lossy(&stderr);
        let detail = if stderr.trim().is_empty() {
            status.to_string()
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

/// The longest side GPUI rasterises an SVG at.
const MOST_PIXELS: f64 = 8192.;

impl Raster {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "raster dimensions are checked against the resvg limit and page points fit in f32"
    )]
    pub fn from_svg(svg: &str) -> Result<Self, RenderError> {
        static RENDERER: LazyLock<SvgRenderer> = LazyLock::new(|| SvgRenderer::new(Arc::new(())));

        let (width, height) = svg_size(svg);
        // a very wide or tall picture is drawn with fewer pixels, at the same size on the page
        let scale = RASTER_SCALE.min(MOST_PIXELS / width.max(height));
        let pixels = |value: f64| {
            let size = (value * scale).ceil().min(MOST_PIXELS);
            if size.is_nan() || size < 1. {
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
        let points = |pixels: u32| (f64::from(pixels) / scale * 72. / 96.) as f32;
        let pdf = png_to_pdf(&png, scale);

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
            OsStr::new(""),
            LIMIT,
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
    fn a_picture_wider_than_the_raster_limit_is_drawn_at_its_own_size() {
        let wide = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4096 20"></svg>"#;
        let raster = Raster::from_svg(wide).unwrap();
        assert_eq!(png_size(&raster.picture.png).unwrap(), (8192, 40));
        assert!((raster.width - 3072.).abs() < 1., "{}", raster.width);
        assert!((raster.height - 15.).abs() < 1., "{}", raster.height);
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

    /// A program at `dir/name` that runs this script.
    #[cfg(unix)]
    fn program(dir: &Path, name: &str, script: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt as _;

        let file = dir.join(name);
        fs::write(&file, script).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o700)).unwrap();
        file
    }

    #[cfg(unix)]
    #[test]
    fn cli_receives_the_source_and_strict_configuration_in_a_temporary_directory() {
        let dir = tempfile::tempdir().unwrap();
        let script = r#"#!/bin/sh
set -e
grep -q 'A --> B' "$2"
grep -q '"securityLevel":"strict"' "$6"
printf '<svg>test</svg>' > "$4"
"#;
        let cli = program(dir.path(), "fake-mmdc", script);
        let config = super::super::applied(false, "%%{init: {\"securityLevel\":\"loose\"}}%%");
        let path = OsStr::new("/usr/bin:/bin");
        let source = "flowchart LR\n  A --> B";
        let svg = run_cli(cli.as_os_str(), path, LIMIT, source, &config).unwrap();
        assert_eq!(svg, "<svg>test</svg>");
    }

    /// diagram-b-31: `mmdc` and the program that runs it are in a folder this process's own PATH
    /// doesn't have.
    #[cfg(unix)]
    #[test]
    fn the_cli_and_its_node_are_found_on_the_path_given() {
        let dir = tempfile::tempdir().unwrap();
        let node = "#!/bin/sh\nprintf '<svg>node</svg>' > \"$5\"\n";
        program(dir.path(), "spectrum-fake-node", node);
        let script = "#!/usr/bin/env spectrum-fake-node\n";
        program(dir.path(), "spectrum-fake-mmdc", script);
        let path = format!("{}:/usr/bin:/bin", dir.path().display());
        let run = |path: &str| {
            let cli = OsStr::new("spectrum-fake-mmdc");
            run_cli(cli, OsStr::new(path), LIMIT, "flowchart LR", &Value::Null)
        };
        assert_eq!(run(&path).unwrap(), "<svg>node</svg>");
        assert!(matches!(run("/usr/bin:/bin"), Err(RenderError::MissingCli)));
    }

    /// diagram-b-31
    #[cfg(unix)]
    #[test]
    fn a_cli_that_hangs_is_stopped_with_what_it_started() {
        let dir = tempfile::tempdir().unwrap();
        let script = "#!/bin/sh\nsleep 30 &\necho $! > \"$0.pid\"\nwait\n";
        let cli = program(dir.path(), "slow", script);
        let limit = Duration::from_millis(1500);
        let started = Instant::now();
        let path = OsStr::new("/usr/bin:/bin");
        let error = run_cli(cli.as_os_str(), path, limit, "", &Value::Null).unwrap_err();
        assert!(matches!(error, RenderError::TimedOut(1)), "{error}");
        assert!(started.elapsed() < Duration::from_secs(15));
        let pid = fs::read_to_string(dir.path().join("slow.pid")).unwrap();
        let alive = || {
            let ps = Command::new("ps")
                .args(["-p", pid.trim()])
                .output()
                .unwrap();
            ps.status.success()
        };
        while alive() {
            assert!(
                started.elapsed() < Duration::from_secs(20),
                "its browser still runs"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}
