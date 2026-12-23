//! Renders the composer offscreen with the real GPU renderer, writing PNGs for the Plan audit
//! against Blueprint 9 (same pattern as spectrum-pdf's snapshot test):
//!
//!     SPECTRUM_SNAPSHOT=1 cargo test -p spectrum-diagram --test snapshot
//!
//! PNGs go to `target/snapshots/composer-*.png` (or `$SPECTRUM_SNAPSHOT_DIR`): the gallery and a
//! diagram on the canvas and as code, at the window's default size and its smallest (860 × 520),
//! light and dark. macOS only. The preview's picture needs PDFium (`cargo xtask fetch-pdfium`).
//! `SPECTRUM_SNAPSHOT_ONLY=plot,draw` keeps to the pictures with one of these in their names.
//! `SPECTRUM_SNAPSHOT_LOCALE=zh-TW` draws them in Traditional Chinese (files end in `-zh-tw`).

#![allow(clippy::unwrap_used)]

#[cfg(target_os = "macos")]
mod mac {
    use futures::future::BoxFuture;
    use gpui_kit::{
        AppContext, AssetSource, Entity, SharedString, VisualTestAppContext, WindowHandle,
        base::Root, px, size,
    };
    use spectrum_diagram::studio::Sheet;
    use spectrum_diagram::{
        ComposerOptions, ComposerView, PreviewCompiler, PreviewError, PreviewJob, PreviewOutcome,
        SheetOutcome, Tab,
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

        /// A circuit's symbols drawn by the TeX on this Mac, when it has one: the canvas then
        /// shows them as the app does.
        fn draw_sheet(&self, sheet: Sheet) -> BoxFuture<'static, SheetOutcome> {
            Box::pin(async move {
                let failed = |why: &str| SheetOutcome {
                    failure: Some(why.to_owned()),
                    ..SheetOutcome::default()
                };
                let tex = Path::new("/Library/TeX/texbin/pdflatex");
                if !tex.exists() {
                    return failed("The symbols need TeX, which isn’t on this Mac.");
                }
                let dir = std::env::temp_dir().join(format!("spectrum-sheet-{}", sheet.key));
                let log = |dir: &Path| {
                    std::fs::read(dir.join("sheet.log"))
                        .map(|log| String::from_utf8_lossy(&log).into_owned())
                        .unwrap_or_default()
                };
                // drawn by a window before this one
                if std::fs::read_to_string(dir.join("sheet.tex")).is_ok_and(|t| t == sheet.tex)
                    && dir.join("sheet.pdf").exists()
                {
                    return SheetOutcome {
                        pdf: Some(dir.join("sheet.pdf")),
                        log: log(&dir),
                        failure: None,
                    };
                }
                if std::fs::create_dir_all(&dir).is_err()
                    || std::fs::write(dir.join("sheet.tex"), &sheet.tex).is_err()
                {
                    return failed("The sheet couldn’t be written.");
                }
                let ran = std::process::Command::new(tex)
                    .args(["-interaction=nonstopmode", "sheet.tex"])
                    .current_dir(&dir)
                    .output();
                let pdf = dir.join("sheet.pdf");
                match (ran, pdf.exists()) {
                    (Ok(_), true) => SheetOutcome {
                        pdf: Some(pdf),
                        log: log(&dir),
                        failure: None,
                    },
                    _ => failed("TeX couldn’t draw the symbols."),
                }
            })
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

    /// Lets TeX draw a circuit's symbols (some seconds a sheet, the first time): until a part of
    /// the drawing is its outlines, or a minute has gone (no TeX or no PDFium here).
    fn sheets(cx: &mut VisualTestAppContext, view: &Entity<ComposerView>) {
        for _ in 0..2400 {
            cx.run_until_parked();
            let drawn = cx.read(|cx| {
                let scene = view.read(cx).session().unwrap().scene();
                scene.items.iter().any(|item| {
                    item.shapes
                        .iter()
                        .any(|shape| matches!(shape, spectrum_diagram::scene::Shape::Path { .. }))
                })
            });
            if drawn {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        settle(cx);
    }

    /// `SPECTRUM_SNAPSHOT_LOCALE`'s locale (`zh-TW`), when the pictures are to be in it.
    fn snapshot_locale() -> Option<spectrum_ui::i18n::Locale> {
        std::env::var("SPECTRUM_SNAPSHOT_LOCALE")
            .ok()
            .and_then(|tag| spectrum_ui::i18n::Locale::from_tag(&tag))
    }

    /// The inspector's title for a resistor, in the pictures' language.
    fn resistor_title() -> &'static str {
        spectrum_ui::i18n::Message::text(
            spectrum_ui::i18n::diagram::circuits::Key::Resistor,
            snapshot_locale().unwrap_or_default(),
        )
    }

    /// Whether the pictures whose names hold this are asked for (`SPECTRUM_SNAPSHOT_ONLY=plot,draw`).
    fn wanted(name: &str) -> bool {
        std::env::var("SPECTRUM_SNAPSHOT_ONLY")
            .map_or(true, |only| only.split(',').any(|part| name.contains(part)))
    }

    fn save(cx: &mut VisualTestAppContext, window: WindowHandle<Root>, name: &str) {
        if !wanted(name) {
            return;
        }
        // an offscreen window draws only when asked, and the canvas fits to the size it measured
        for _ in 0..3 {
            cx.capture_screenshot(window.into()).unwrap();
            settle(cx);
        }
        let image = cx.capture_screenshot(window.into()).unwrap();
        let suffix = snapshot_locale().map_or("", spectrum_ui::i18n::Locale::file_suffix);
        let path = out_dir().join(format!("{name}{suffix}.png"));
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

    /// DC24: a circuit's style, tall enough to show its Symbol sets rows, each with what it adds
    /// and its clash with a preamble that loads stanli.
    fn circuit_sets(
        cx: &mut VisualTestAppContext,
        root: &Path,
        pdf: Option<&PathBuf>,
        size: (f32, f32),
        tag: &str,
    ) {
        let circuit = Some("diagrams/amplifier.tex");
        let (window, view) = open(cx, root, circuit, pdf.cloned(), (size.0, 1500.));
        cx.update(|cx| {
            view.update(cx, |v, cx| {
                v.set_project_loads(
                    ["stanli".to_owned()].into(),
                    std::collections::HashSet::new(),
                    cx,
                );
            });
        });
        // the palette's Symbol sets… at the foot of the parts opens them in the Style
        cx.simulate_click(
            window.into(),
            gpui_kit::point(px(103.), px(814.)),
            gpui_kit::Modifiers::default(),
        );
        settle(cx);
        save(cx, window, &format!("composer-circuit-sets{tag}"));
    }

    /// A plot's own page, printed by the TeX on this Mac.
    fn printed(
        root: &Path,
        plot: &spectrum_diagram::Session,
        name: &str,
        pdf: Option<&PathBuf>,
    ) -> Option<PathBuf> {
        // no PDFium to show it with
        pdf?;
        let tex = format!("{name}.tex");
        std::fs::write(root.join(&tex), plot.code()).unwrap();
        let ran = std::process::Command::new("/Library/TeX/texbin/pdflatex")
            .args(["-interaction=batchmode", &tex])
            .current_dir(root)
            .output();
        ran.ok()?
            .status
            .success()
            .then(|| root.join(format!("{name}.pdf")))
    }

    /// The plot form (B-101): the axes with nothing selected, a series of three kinds with its
    /// fold open, an annotation, and a panel of a group. Each form's foot as well.
    fn plot_form(
        cx: &mut VisualTestAppContext,
        root: &Path,
        pdf: Option<&PathBuf>,
        size: (f32, f32),
        tag: &str,
    ) {
        use spectrum_diagram::studio::{CodeContext, FieldValue};
        use spectrum_diagram::{DiagramLanguage, Drawing, Session, format};
        let read = |text: &str| {
            Session::open(
                text,
                DiagramLanguage::Tikz,
                &spectrum_diagram::studios::built_in(),
                CodeContext::default(),
            )
        };
        let rel = "diagrams/form.tex";
        std::fs::write(
            root.join("load.csv"),
            "time,load,error\n0,5,0.4\n1,6,0.3\n2,2,0.5\n3,3,0.4\n",
        )
        .unwrap();
        let text = spectrum_diagram::catalogue::starter("plot")
            .and_then(spectrum_diagram::catalogue::Starter::file_text)
            .unwrap();
        let mut plot = read(text);
        let on = |id: &str| [id.to_owned()];
        let mut set = |id: &str, field: &str, value: &str| {
            let value = FieldValue::Text(value.into());
            assert!(plot.set_field(&on(id), field, &value), "{id} {field}");
        };
        set("s1", "line", "dashed");
        set("s1", "colour", "#1f4e9c");
        set("s1", "legend", "$f(x)$");
        let points = plot.run(&[], "add-series").unwrap();
        let data = plot.run(&[], "add-series").unwrap();
        let point = plot.run(&[], "add-annotation").unwrap();
        for (id, kind) in [(&points, "points"), (&data, "data")] {
            assert!(plot.set_field(id, "kind", &FieldValue::Text(kind.into())));
        }
        for (field, value) in [("file", "load.csv"), ("x", "time"), ("y", "load")] {
            assert!(plot.set_field(&data, field, &FieldValue::Text(value.into())));
        }
        std::fs::write(root.join(rel), plot.file_text()).unwrap();
        let page = printed(root, &plot, "form", pdf);
        // the same with something set under each fold, which opens it
        let mut set = |id: &str, field: &str, value: &str| {
            let value = FieldValue::Text(value.into());
            assert!(plot.set_field(&on(id), field, &value), "{id} {field}");
        };
        set("axis", "width", "9");
        set("axis", "height", "6");
        set(&points[0], "mark", "square*");
        set(&points[0], "colour", "teal");
        set(&data[0], "yerr", "error");
        set(&point[0], "colour", "blue!50");
        let open_page = printed(root, &plot, "form-open", pdf);
        let opened = "diagrams/form-open.tex";
        std::fs::write(root.join(opened), plot.file_text()).unwrap();
        // a file that isn't there: the canvas says so
        let file = FieldValue::Text("old-readings.csv".into());
        assert!(plot.set_field(&data, "file", &file));
        let gone = "diagrams/form-gone.tex";
        std::fs::write(root.join(gone), plot.file_text()).unwrap();
        for (name, rel, picked) in [
            ("data-gone", gone, Vec::new()),
            ("axes", rel, Vec::new()),
            ("axes-open", opened, Vec::new()),
            ("function-open", rel, on("s1").to_vec()),
            ("points", rel, points.clone()),
            ("points-open", opened, points),
            ("data", rel, data.clone()),
            ("data-open", opened, data),
            ("annotation-open", opened, point),
        ] {
            let page = if rel == opened { &open_page } else { &page };
            let pdf = page.as_ref().or(pdf);
            let (window, view) = open(cx, root, Some(rel), pdf.cloned(), size);
            cx.update(|cx| view.update(cx, |v, cx| v.select(&picked, cx)));
            save(cx, window, &format!("composer-plot-{name}{tag}"));
            // the rest of a form taller than the window
            cx.simulate_event(
                window.into(),
                gpui_kit::ScrollEvent {
                    position: gpui_kit::point(px(size.0 - 100.), px(400.)),
                    delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-2000.))),
                    ..Default::default()
                },
            );
            save(cx, window, &format!("composer-plot-{name}-foot{tag}"));
            if name == "function-open" {
                // the round swatch at the foot, over the box for the colour
                let at = gpui_kit::point(px(size.0 - 177.), px(size.1 - 57.));
                cx.simulate_click(window.into(), at, gpui_kit::Modifiers::default());
                save(cx, window, &format!("composer-plot-colour{tag}"));
            }
            if name == "axes" {
                let (window, _) = open(cx, root, Some(rel), pdf.cloned(), size);
                let at = gpui_kit::point(px(size.0 - 98.), px(97.));
                cx.simulate_click(window.into(), at, gpui_kit::Modifiers::default());
                save(cx, window, &format!("composer-plot-menu{tag}"));
            }
        }
        let group = serde_json::json!({
            "language": "tikz", "pkg": "pgfplots", "version": 5, "style": {},
            "model": { "panels": [
                { "title": "First", "series": [{ "id": "s1", "expr": "x^2" }] },
                { "title": "Second", "series": [{ "id": "s1", "expr": "sin(x)" }] },
            ] },
        });
        let drawing = Drawing::from_json(&group.to_string()).unwrap();
        // the drawing without its code: a change on the canvas writes it
        let mut group = read(&format::diagram_file_text(&drawing, "", None));
        assert!(group.set_style("groupColumns", &FieldValue::Number(1.)));
        assert!(group.set_style("groupColumns", &FieldValue::Number(2.)));
        std::fs::write(root.join("diagrams/group.tex"), group.file_text()).unwrap();
        let page = printed(root, &group, "group", pdf);
        let pdf = page.as_ref().or(pdf);
        let file = Some("diagrams/group.tex");
        let (window, view) = open(cx, root, file, pdf.cloned(), size);
        cx.update(|cx| view.update(cx, |v, cx| v.select(&on("p1-axis"), cx)));
        save(cx, window, &format!("composer-plot-group{tag}"));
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
            ("beam.tex", "figures/structure-1.tex"),
            ("chart.mmd", "figures/mermaid-1.mmd"),
        ] {
            std::fs::write(root.join("diagrams").join(name), fixture(from)).unwrap();
        }
        let amplifier = spectrum_diagram::catalogue::starter("common-emitter")
            .and_then(spectrum_diagram::catalogue::Starter::file_text)
            .unwrap();
        std::fs::write(root.join("diagrams/amplifier.tex"), amplifier).unwrap();
        // a picture for the preview, when PDFium is here to draw it
        let pdf = spectrum_pdf::PdfEngine::shared().ok().map(|_| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../spectrum-pdf/tests/fixtures/three-pages.pdf")
        });

        for (mode, look) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            cx.update(|cx| {
                SpectrumTheme::apply(mode, ColourStyle::Spectrum, cx);
                if let Some(locale) = snapshot_locale() {
                    spectrum_ui::set_locale(locale, cx);
                }
            });
            for (size, width) in [((1180., 760.), ""), ((860., 520.), "-narrow")] {
                let tag = format!("{width}-{look}");
                plot_form(&mut cx, root, pdf.as_ref(), size, &tag);
                structures_and_maths(&mut cx, root, pdf.as_ref(), size, &tag);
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

                // a circuit: its parts drawn by this Mac's TeX, one of them selected with its
                // folds, and its drawing's style with the symbol sets
                let circuit = Some("diagrams/amplifier.tex");
                let (window, view) = open(&mut cx, root, circuit, pdf.clone(), size);
                sheets(&mut cx, &view);
                assert_eq!(cx.read(|cx| view.read(cx).tab()), Some(Tab::Draw));
                save(&mut cx, window, &format!("composer-circuit{width}-{look}"));
                let resistor = cx.read(|cx| {
                    let session = view.read(cx).session().unwrap();
                    let (studio, drawing) = (session.studio().unwrap(), session.drawing().unwrap());
                    session
                        .scene()
                        .items
                        .iter()
                        .map(|item| vec![item.id.clone()])
                        .find(|id| {
                            studio
                                .inspector(drawing, id)
                                .is_some_and(|i| i.title == resistor_title())
                        })
                        .unwrap()
                });
                cx.update(|cx| view.update(cx, |v, cx| v.select(&resistor, cx)));
                save(
                    &mut cx,
                    window,
                    &format!("composer-circuit-part{width}-{look}"),
                );

                circuit_sets(&mut cx, root, pdf.as_ref(), size, &tag);

                // a studio that isn't built yet opens as code; Mermaid has no compiled preview
                let unbuilt = Some("diagrams/beam.tex");
                let (window, _) = open(&mut cx, root, unbuilt, pdf.clone(), size);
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
