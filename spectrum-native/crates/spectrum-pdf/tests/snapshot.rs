//! Renders the `PdfPanel` offscreen with the real GPU renderer and PDFium, writing PNGs (same
//! pattern as spectrum-app's snapshot test; session 4b wires the panel into the workspace):
//!
//!     SPECTRUM_SNAPSHOT=1 cargo test -p spectrum-pdf --test snapshot
//!
//! PNGs go to `target/snapshots/pdf-*.png` (or `$SPECTRUM_SNAPSHOT_DIR`). macOS only; skips
//! without PDFium (`cargo xtask fetch-pdfium`). `SPECTRUM_SNAPSHOT_LOCALE=zh-TW` draws the pane in
//! Traditional Chinese, each file's name ending in `-zh-tw`.

#![allow(clippy::unwrap_used)]

#[cfg(target_os = "macos")]
mod mac {
    use gpui_kit::{
        AppContext, AssetSource, Context, Entity, Focusable, IntoElement, ParentElement, Render,
        SharedString, Styled, VisualTestAppContext, Window, WindowHandle, base::Root, div, px,
        size,
    };
    use spectrum_pdf::{PageColour, PdfEngine, PdfPanel, Zoom};
    use spectrum_theme::{ColourStyle, SpectrumTheme, ThemeMode};
    use std::borrow::Cow;
    use std::path::PathBuf;
    use std::time::Duration;

    /// The app's assets plus the blueprint's line icons (`assets/icons`), as session 1f serves them.
    struct Assets;

    impl AssetSource for Assets {
        fn load(&self, path: &str) -> gpui_kit::Result<Option<Cow<'static, [u8]>>> {
            if path.starts_with("icons/") {
                let file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../assets")
                    .join(path);
                // the Lucide set (`icons/<name>.svg`) comes from spectrum-ui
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

    /// The pane as the workspace frames it: app background, 16 px panel.
    struct Frame(Entity<PdfPanel>);

    impl Render for Frame {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let theme = cx.global::<SpectrumTheme>();
            div()
                .size_full()
                .p(px(8.))
                .bg(theme.bg_app)
                .child(spectrum_ui::panel(theme).size_full().child(self.0.clone()))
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

    /// Lets the PDFium thread finish and the panel redraw.
    fn settle(cx: &mut VisualTestAppContext) {
        for _ in 0..40 {
            cx.run_until_parked();
            std::thread::sleep(Duration::from_millis(15));
        }
        cx.run_until_parked();
    }

    /// Draws the window a few times, letting work finish between: an offscreen window draws only
    /// when asked, and a size measured while painting needs the next frame.
    fn draw(cx: &mut VisualTestAppContext, window: WindowHandle<Root>) {
        for _ in 0..3 {
            cx.capture_screenshot(window.into()).unwrap();
            settle(cx);
        }
    }

    /// `SPECTRUM_SNAPSHOT_LOCALE`'s locale, when the pictures are to be in it.
    fn locale() -> Option<spectrum_ui::i18n::Locale> {
        std::env::var("SPECTRUM_SNAPSHOT_LOCALE")
            .ok()
            .and_then(|tag| spectrum_ui::i18n::Locale::from_tag(&tag))
    }

    fn save(cx: &mut VisualTestAppContext, window: WindowHandle<Root>, name: &str) {
        draw(cx, window);
        let image = cx.capture_screenshot(window.into()).unwrap();
        let suffix = locale().map_or("", spectrum_ui::i18n::Locale::file_suffix);
        let path = out_dir().join(format!("{name}{suffix}.png"));
        image.save(&path).unwrap();
        eprintln!("wrote {}", path.display());
    }

    fn open(
        cx: &mut VisualTestAppContext,
        mode: ThemeMode,
        colour: PageColour,
        zoom: Zoom,
    ) -> (WindowHandle<Root>, Entity<PdfPanel>) {
        open_sized(cx, mode, colour, zoom, 640., "three-pages.pdf")
    }

    fn open_sized(
        cx: &mut VisualTestAppContext,
        mode: ThemeMode,
        colour: PageColour,
        zoom: Zoom,
        width: f32,
        file: &str,
    ) -> (WindowHandle<Root>, Entity<PdfPanel>) {
        cx.update(|cx| SpectrumTheme::apply(mode, ColourStyle::Spectrum, cx));
        let mut panel = None;
        let window = cx
            .open_offscreen_window(size(px(width), px(820.)), |window, cx| {
                let view = cx.new(|cx| PdfPanel::new(window, cx));
                panel = Some(view.clone());
                let frame = cx.new(|_| Frame(view));
                cx.new(|cx| Root::new(frame, window, cx))
            })
            .unwrap();
        let panel = panel.unwrap();
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(file);
        cx.update(|cx| {
            panel.update(cx, |p, cx| {
                p.set_page_colour(colour, cx);
                p.set_zoom(zoom, cx);
                p.open(fixture, cx);
            });
        });
        settle(cx);
        (window, panel)
    }

    pub fn main() {
        if std::env::var_os("SPECTRUM_SNAPSHOT").is_none() {
            eprintln!("snapshot: skipped (set SPECTRUM_SNAPSHOT=1 to render)");
            return;
        }
        if let Err(e) = PdfEngine::shared() {
            eprintln!("snapshot: skipped ({e})");
            return;
        }
        let platform = gpui_kit::platform::current_platform(false);
        let mut cx = VisualTestAppContext::with_asset_source(platform, std::sync::Arc::new(Assets));
        cx.update(|cx| {
            spectrum_theme::init(cx);
            spectrum_pdf::bind_keys(cx);
            if let Some(locale) = locale() {
                spectrum_ui::set_locale(locale, cx);
            }
        });

        let (window, panel) = open(&mut cx, ThemeMode::Light, PageColour::White, Zoom::FitWidth);
        save(&mut cx, window, "pdf-light");
        let fixture =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/three-pages.pdf");

        // a reload keeps the drawn pages until the new ones are ready: no white flash
        cx.update(|cx| panel.update(cx, |p, cx| p.open(fixture.clone(), cx)));
        cx.run_until_parked();
        let (held, _) = cx.read(|cx| panel.read(cx).cache_bytes());
        assert!(held > 0, "the old pages stay while the reload draws");
        save(&mut cx, window, "pdf-reloading-light");
        settle(&mut cx);

        // Cmd+= zooms in from fit width
        cx.update_window(window.into(), |_, window, cx| {
            window.focus(&panel.focus_handle(cx), cx);
        })
        .unwrap();
        cx.simulate_keystrokes(window.into(), "cmd-=");
        settle(&mut cx);
        let zoom = cx.read(|cx| panel.read(cx).zoom());
        assert!(matches!(zoom, Zoom::Scale(_)), "Cmd+= zooms: {zoom:?}");
        save(&mut cx, window, "pdf-zoomed-light");

        let (window, _) = open(&mut cx, ThemeMode::Light, PageColour::Sepia, Zoom::FitPage);
        save(&mut cx, window, "pdf-sepia-fit-page");
        let (window, _) = open(&mut cx, ThemeMode::Dark, PageColour::Dark, Zoom::FitWidth);
        save(&mut cx, window, "pdf-dark");
        let (window, panel) = open(
            &mut cx,
            ThemeMode::Dark,
            PageColour::Black,
            Zoom::Scale(0.5),
        );
        save(&mut cx, window, "pdf-black-50");
        let pages = cx.read(|cx| panel.read(cx).page());
        assert_eq!(pages, Some((0, 3)));

        extras(&mut cx);
        marks(&mut cx);
    }

    /// Session 4c: the sidebar (Contents, Pages), Find, two-page view, a page by number, and the
    /// bar at the narrowest pane (240 px), light and dark.
    fn extras(cx: &mut VisualTestAppContext) {
        use spectrum_pdf::SidebarTab;
        for (mode, colour, name) in [
            (ThemeMode::Light, PageColour::White, "light"),
            (ThemeMode::Dark, PageColour::Dark, "dark"),
        ] {
            let (window, panel) = open_sized(cx, mode, colour, Zoom::FitWidth, 640., "links.pdf");
            cx.update(|cx| {
                panel.update(cx, |p, cx| p.set_sidebar(true, SidebarTab::Contents, cx));
            });
            settle(cx);
            let outline = cx.read(|cx| panel.read(cx).outline().len());
            assert_eq!(outline, 3, "the bookmarks are read");
            save(cx, window, &format!("pdf-contents-{name}"));

            cx.update(|cx| {
                panel.update(cx, |p, cx| p.set_sidebar(true, SidebarTab::Pages, cx));
            });
            settle(cx);
            save(cx, window, &format!("pdf-pages-{name}"));

            cx.update(|cx| {
                panel.update(cx, |p, cx| {
                    p.set_sidebar(false, SidebarTab::Pages, cx);
                    p.go_to_page(1, cx);
                });
            });
            draw(cx, window);
            assert_eq!(cx.read(|cx| panel.read(cx).page()), Some((1, 2)));
            cx.update_window(window.into(), |_, window, cx| {
                window.focus(&panel.focus_handle(cx), cx);
            })
            .unwrap();
            cx.simulate_keystrokes(window.into(), "cmd-f z e b r a");
            // Find waits 200 ms after typing stops (the test clock)
            cx.advance_clock(Duration::from_millis(300));
            settle(cx);
            let found = cx.read(|cx| panel.read(cx).find_count());
            assert_eq!(found, Some(3), "zebra, zebra and Zebra are marked");
            save(cx, window, &format!("pdf-find-{name}"));
            cx.simulate_keystrokes(window.into(), "escape");
            cx.simulate_keystrokes(window.into(), "home");
            draw(cx, window);
            assert_eq!(cx.read(|cx| panel.read(cx).page()), Some((0, 2)));

            let (window, panel) =
                open_sized(cx, mode, colour, Zoom::FitWidth, 900., "three-pages.pdf");
            cx.update(|cx| panel.update(cx, |p, cx| p.set_spread(true, cx)));
            settle(cx);
            save(cx, window, &format!("pdf-two-page-{name}"));

            let (window, _) = open_sized(cx, mode, colour, Zoom::FitWidth, 240., "links.pdf");
            save(cx, window, &format!("pdf-narrow-{name}"));
        }
    }
    /// Session 11c: a page's text selected (Select all on a page) and copied, two sticky notes and the Notes
    /// list, and the pane's message wrapping at its narrowest (240 px), light and dark.
    fn marks(cx: &mut VisualTestAppContext) {
        use spectrum_pdf::{NoteMark, SidebarTab};
        for (mode, colour, name) in [
            (ThemeMode::Light, PageColour::White, "light"),
            (ThemeMode::Dark, PageColour::Dark, "dark"),
        ] {
            let (window, panel) = open_sized(cx, mode, colour, Zoom::FitWidth, 640., "links.pdf");
            draw(cx, window);
            let note = |id: &str, x: f32, y: f32, text: &str| NoteMark {
                id: id.into(),
                page: 0,
                x,
                y,
                text: text.into(),
            };
            cx.update(|cx| {
                panel.update(cx, |p, cx| {
                    p.set_notes(
                        vec![
                            note("a", 90., 120., "Check this definition against the notes"),
                            note("b", 300., 260., "Cite the survey here"),
                        ],
                        cx,
                    );
                    p.select_page(Some(0), cx);
                });
            });
            draw(cx, window);
            cx.update(|cx| panel.update(cx, |p, cx| p.select_page(Some(0), cx)));
            let text = cx
                .read(|cx| panel.read(cx).selected_text())
                .unwrap_or_default();
            assert!(
                text.to_lowercase().contains("zebra"),
                "the page's text is selected: {text:?}"
            );
            save(cx, window, &format!("pdf-selection-notes-{name}"));
            cx.update(|cx| panel.update(cx, |p, cx| p.set_sidebar(true, SidebarTab::Notes, cx)));
            save(cx, window, &format!("pdf-notes-tab-{name}"));
            // the sidebar at its narrowest
            let (window, panel) = open_sized(cx, mode, colour, Zoom::FitWidth, 300., "links.pdf");
            draw(cx, window);
            cx.update(|cx| {
                panel.update(cx, |p, cx| {
                    p.set_notes(vec![note("a", 90., 120., "Check this definition")], cx);
                    p.set_sidebar(true, SidebarTab::Notes, cx);
                });
            });
            save(cx, window, &format!("pdf-notes-tab-narrow-{name}"));

            // nothing to show: the message wraps in the narrowest pane
            cx.update(|cx| SpectrumTheme::apply(mode, ColourStyle::Spectrum, cx));
            let window = cx
                .open_offscreen_window(size(px(240.), px(520.)), |window, cx| {
                    let view = cx.new(|cx| PdfPanel::new(window, cx));
                    let frame = cx.new(|_| Frame(view));
                    cx.new(|cx| Root::new(frame, window, cx))
                })
                .unwrap();
            save(cx, window, &format!("pdf-message-narrow-{name}"));
        }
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
