//! Renders the composer offscreen with the real GPU renderer, writing PNGs for the Plan audit
//! against Blueprint 9 (same pattern as spectrum-pdf's snapshot test):
//!
//!     SPECTRUM_SNAPSHOT=1 cargo test -p spectrum-diagram --test snapshot
//!
//! PNGs go to `target/snapshots/composer-*.png` (or `$SPECTRUM_SNAPSHOT_DIR`): the gallery and a
//! diagram on the canvas and as code, at the window's default size and its smallest (860 × 520),
//! light and dark. macOS only. The preview's picture needs PDFium (`cargo xtask fetch-pdfium`).

#![allow(clippy::unwrap_used)]

#[cfg(target_os = "macos")]
mod mac {
    use futures::future::BoxFuture;
    use gpui_kit::{
        AppContext, AssetSource, Entity, SharedString, VisualTestAppContext, WindowHandle,
        base::Root, px, size,
    };
    use spectrum_diagram::{
        ComposerOptions, ComposerView, PreviewCompiler, PreviewError, PreviewJob, PreviewOutcome,
        Tab,
    };
    use spectrum_theme::{ColourStyle, SpectrumTheme, ThemeMode};
    use std::borrow::Cow;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::Duration;

    /// The app's assets plus the blueprint's line icons (`assets/icons`).
    struct Assets;

    impl AssetSource for Assets {
        fn load(&self, path: &str) -> gpui_kit::Result<Option<Cow<'static, [u8]>>> {
            if path.starts_with("icons/") {
                let file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../assets")
                    .join(path);
                if let Ok(bytes) = std::fs::read(file) {
                    return Ok(Some(Cow::Owned(bytes)));
                }
            }
            spectrum_ui::Assets.load(path)
        }

        fn list(&self, path: &str) -> gpui_kit::Result<Vec<SharedString>> {
            spectrum_ui::Assets.list(path)
        }
    }

    /// A compiler that answers with a PDF made elsewhere, or with an error at a line.
    struct Stub {
        pdf: Option<PathBuf>,
    }

    impl PreviewCompiler for Stub {
        fn compile(&self, _: PreviewJob) -> BoxFuture<'static, PreviewOutcome> {
            let outcome = match &self.pdf {
                Some(pdf) => PreviewOutcome {
                    pdf: Some(pdf.clone()),
                    ..PreviewOutcome::default()
                },
                None => PreviewOutcome {
                    errors: vec![PreviewError {
                        line: Some(6),
                        message: "Undefined control sequence \\nod".into(),
                    }],
                    log: "! Undefined control sequence.\nl.6 \\nod\n".into(),
                    ..PreviewOutcome::default()
                },
            };
            Box::pin(async move { outcome })
        }
    }

    fn out_dir() -> PathBuf {
        let dir = std::env::var_os("SPECTRUM_SNAPSHOT_DIR").map_or_else(
            || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/snapshots"),
            PathBuf::from,
        );
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Lets the file reads and the preview's picture finish, and the view redraw.
    fn settle(cx: &mut VisualTestAppContext) {
        for _ in 0..20 {
            cx.run_until_parked();
            std::thread::sleep(Duration::from_millis(15));
        }
        cx.run_until_parked();
    }

    fn save(cx: &mut VisualTestAppContext, window: WindowHandle<Root>, name: &str) {
        // an offscreen window draws only when asked, and the canvas fits to the size it measured
        for _ in 0..3 {
            cx.capture_screenshot(window.into()).unwrap();
            settle(cx);
        }
        let image = cx.capture_screenshot(window.into()).unwrap();
        let path = out_dir().join(format!("{name}.png"));
        image.save(&path).unwrap();
        eprintln!("wrote {}", path.display());
    }

    fn fixture(path: &str) -> String {
        let all: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(include_str!("fixtures/compat.json")).unwrap();
        all[path].as_str().unwrap().to_owned()
    }

    fn open(
        cx: &mut VisualTestAppContext,
        root: &Path,
        file: Option<&str>,
        pdf: Option<PathBuf>,
        (width, height): (f32, f32),
    ) -> (WindowHandle<Root>, Entity<ComposerView>) {
        let options = ComposerOptions {
            root: root.to_path_buf(),
            settings_file: None,
            studios: spectrum_diagram::studios::built_in(),
            compiler: Arc::new(Stub { pdf }),
            typst_version: String::new(),
            typst_document: false,
            typst_built_in: true,
        };
        let file = file.map(str::to_owned);
        let mut view = None;
        let window = cx
            .open_offscreen_window(size(px(width), px(height)), |window, cx| {
                let composer = cx.new(|cx| ComposerView::new(options, file, window, cx));
                view = Some(composer.clone());
                cx.new(|cx| Root::new(composer, window, cx))
            })
            .unwrap();
        settle(cx);
        (window, view.unwrap())
    }

    /// Session 9d's studios (Blueprints 9B and 9C): 2.8's own starters on the canvas, each kind
    /// of drawing on its sub-tab, and a part clicked for its inspector.
    fn structures_and_maths(
        cx: &mut VisualTestAppContext,
        root: &Path,
        pdf: Option<&PathBuf>,
        size: (f32, f32),
        tag: &str,
    ) {
        for (name, starter) in [
            ("beam", "structure"),
            ("truss", "pratt-truss"),
            ("frame", "three-hinged-frame"),
            ("mohr", "mohr"),
            ("gate", "gate"),
            ("vectors", "vector-projections"),
            ("conic", "conic"),
        ] {
            let text = spectrum_diagram::catalogue::starter(starter)
                .and_then(spectrum_diagram::catalogue::Starter::file_text)
                .unwrap();
            let rel = format!("diagrams/9d-{name}.tex");
            std::fs::write(root.join(&rel), text).unwrap();
            let (window, view) = open(cx, root, Some(&rel), pdf.cloned(), size);
            assert_eq!(cx.read(|cx| view.read(cx).tab()), Some(Tab::Draw), "{name}");
            save(cx, window, &format!("composer-9d-{name}{tag}"));
            // everything selected: the inspector's rows for a selection
            if matches!(name, "beam" | "vectors") {
                cx.update_window(window.into(), |_, window, cx| {
                    view.update(cx, |v, cx| v.set_tab(Tab::Draw, window, cx));
                })
                .unwrap();
                cx.simulate_keystrokes(window.into(), "cmd-a");
                save(cx, window, &format!("composer-9d-{name}-selected{tag}"));
            }
            // nothing above wrote a file that nothing changed
            assert_eq!(
                std::fs::read_to_string(root.join(&rel)).unwrap(),
                text,
                "{name}"
            );
        }
    }

    pub fn main() {
        if std::env::var_os("SPECTRUM_SNAPSHOT").is_none() {
            eprintln!("snapshot: skipped (set SPECTRUM_SNAPSHOT=1 to render)");
            return;
        }
        let platform = gpui_kit::platform::current_platform(false);
        let mut cx = VisualTestAppContext::with_asset_source(platform, Arc::new(Assets));
        cx.update(|cx| {
            spectrum_theme::init(cx);
            spectrum_editor::init(cx);
            spectrum_diagram::bind_keys(cx);
        });
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("diagrams")).unwrap();
        for (name, from) in [
            ("flow.tex", "figures/diagram-1.tex"),
            ("circuit.tex", "figures/circuit-1.tex"),
            ("chart.mmd", "figures/mermaid-1.mmd"),
        ] {
            std::fs::write(root.join("diagrams").join(name), fixture(from)).unwrap();
        }
        // a picture for the preview, when PDFium is here to draw it
        let pdf = spectrum_pdf::PdfEngine::shared().ok().map(|_| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../spectrum-pdf/tests/fixtures/three-pages.pdf")
        });

        for (mode, look) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            cx.update(|cx| SpectrumTheme::apply(mode, ColourStyle::Spectrum, cx));
            for (size, width) in [((1180., 760.), ""), ((860., 520.), "-narrow")] {
                structures_and_maths(
                    &mut cx,
                    root,
                    pdf.as_ref(),
                    size,
                    &format!("{width}-{look}"),
                );
                let (window, _) = open(&mut cx, root, None, None, size);
                save(&mut cx, window, &format!("composer-gallery{width}-{look}"));

                let flow = Some("diagrams/flow.tex");
                let (window, view) = open(&mut cx, root, flow, pdf.clone(), size);
                assert_eq!(cx.read(|cx| view.read(cx).tab()), Some(Tab::Draw));
                save(&mut cx, window, &format!("composer-draw{width}-{look}"));

                // one part clicked (Start, where the fitted canvas draws it at the default
                // size): the inspector's fields for it
                if width.is_empty() {
                    cx.simulate_click(
                        window.into(),
                        gpui_kit::point(px(404.), px(215.)),
                        gpui_kit::Modifiers::default(),
                    );
                    save(&mut cx, window, &format!("composer-part-{look}"));
                }

                // everything selected
                cx.update_window(window.into(), |_, window, cx| {
                    view.update(cx, |v, cx| v.set_tab(Tab::Draw, window, cx));
                })
                .unwrap();
                cx.simulate_keystrokes(window.into(), "cmd-a");
                save(&mut cx, window, &format!("composer-selected{width}-{look}"));

                // the code, with a compile that failed at a line
                let (window, view) = open(&mut cx, root, flow, None, size);
                cx.update_window(window.into(), |_, window, cx| {
                    view.update(cx, |v, cx| v.set_tab(Tab::Code, window, cx));
                })
                .unwrap();
                save(&mut cx, window, &format!("composer-code{width}-{look}"));

                // a studio that isn't built yet opens as code; Mermaid has no compiled preview
                let circuit = Some("diagrams/circuit.tex");
                let (window, _) = open(&mut cx, root, circuit, pdf.clone(), size);
                save(&mut cx, window, &format!("composer-unbuilt{width}-{look}"));
            }
            let (window, _) = open(
                &mut cx,
                root,
                Some("diagrams/chart.mmd"),
                None,
                (1180., 760.),
            );
            save(&mut cx, window, &format!("composer-mermaid-{look}"));
        }
        // nothing above wrote a file that nothing changed
        assert_eq!(
            std::fs::read_to_string(root.join("diagrams/flow.tex")).unwrap(),
            fixture("figures/diagram-1.tex")
        );
    }
}

#[cfg(target_os = "macos")]
fn main() {
    mac::main();
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("snapshot: skipped (GPUI's visual test context is macOS-only)");
}
