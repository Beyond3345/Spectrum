//! The plan's targets for the editor view, measured in a real (offscreen) window with the Mac
//! text system: a 20,000-line .tex opens and draws its first frame in under 30 ms, and a
//! keystroke or a scroll step draws its frame in under 4 ms (p99).
//!
//! It opens real windows, so plain `cargo test` skips it. Run:
//!
//!     cargo test --release -p spectrum-editor --test frames -- --ignored --nocapture
//!
//! GPUI's visual test context is macOS-only; elsewhere this binary only says it skipped.

// a test binary with its own main (see Cargo.toml), so clippy's test exemption doesn't reach it
#![allow(clippy::unwrap_used)]

#[cfg(target_os = "macos")]
mod mac {
    use std::fmt::Write as _;
    use std::time::{Duration, Instant};

    use gpui::{
        AnyWindowHandle, AppContext, Entity, Keystroke, Modifiers, Pixels, ScrollDelta,
        ScrollEvent, VisualTestAppContext, point, px, size,
    };
    use spectrum_editor::{EditorView, Language, SelectionSet, SharedDocument};
    use spectrum_theme::{ColourStyle, SpectrumTheme, ThemeMode};

    /// The same paper-shaped file as `tests/perf.rs`: sections, prose with maths, CJK and
    /// emoji, equations and lists.
    fn generate_tex(lines: usize) -> String {
        let prose = [
            "The quick brown fox jumps over the lazy dog while the \\emph{editor} measures how long a frame takes to draw on screen.",
            "Let $f \\colon X \\to Y$ be a continuous map between compact Hausdorff spaces, and suppose \\cite{knuth84} holds for every $x \\in X$.",
            "我們喺呢度寫一段中文，用嚟測試 CJK 字元嘅排版同埋 UTF-16 轉換，仲有 emoji 😀 同 \\textbf{粗體}。",
            "% a comment line that explains the next environment and should be coloured as a comment",
        ];
        let mut out =
            String::from("\\documentclass{article}\n\\usepackage{amsmath}\n\\begin{document}\n");
        for i in 0..lines - 4 {
            // writing to a String cannot fail
            let _ = match i % 12 {
                0 => writeln!(out, "\\section{{Section {i}}}\\label{{sec:{i}}}"),
                1 | 2 | 3 | 7 | 8 => writeln!(out, "{}", prose[i % 4]),
                4 => writeln!(out, "\\begin{{align*}}"),
                5 => writeln!(
                    out,
                    "  a_{{{i}}} &= \\int_0^1 x^{{{i}}} \\, dx + \\sum_{{k=1}}^{{n}} \\frac{{1}}{{k^2}} \\\\"
                ),
                6 => writeln!(out, "\\end{{align*}}"),
                9 => writeln!(out, "\\begin{{enumerate}}"),
                10 => writeln!(
                    out,
                    "  \\item Find the domain of $f$ and show that it is closed."
                ),
                _ => writeln!(out, "\\end{{enumerate}}"),
            };
        }
        out.push_str("\\end{document}\n");
        out
    }

    fn report(label: &str, mut samples: Vec<Duration>) -> Duration {
        samples.sort();
        let p99 = samples[samples.len() * 99 / 100];
        eprintln!(
            "{label:<44} n={:<5} median {:>9.2?}  p99 {:>9.2?}  max {:>9.2?}",
            samples.len(),
            samples[samples.len() / 2],
            p99,
            samples[samples.len() - 1]
        );
        p99
    }

    fn draw(cx: &mut VisualTestAppContext, window: AnyWindowHandle) {
        cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
    }

    fn open(
        cx: &mut VisualTestAppContext,
        text: &str,
        width: Pixels,
    ) -> (AnyWindowHandle, Entity<EditorView>) {
        let mut view = None;
        let window = cx
            .open_offscreen_window(size(width, px(800.)), |window, cx| {
                let document = cx.new(|cx| SharedDocument::new(text, Some(Language::Latex), cx));
                let editor = cx.new(|cx| EditorView::new(document, window, cx));
                view = Some(editor.clone());
                editor
            })
            .unwrap();
        let window: AnyWindowHandle = window.into();
        draw(cx, window);
        (window, view.unwrap())
    }

    // one measuring script, read from top to bottom
    #[allow(clippy::too_many_lines)]
    pub fn main() {
        if !std::env::args().any(|arg| arg == "--ignored") {
            eprintln!("frames: skipped (timing; run in release with -- --ignored --nocapture)");
            return;
        }
        let mut cx = VisualTestAppContext::new(gpui_platform::current_platform(false));
        cx.update(|cx| {
            spectrum_theme::init(cx);
            SpectrumTheme::apply(ThemeMode::Light, ColourStyle::Spectrum, cx);
            spectrum_editor::init(cx);
        });
        let text = generate_tex(20_000);

        // the first window of a run pays for the Metal device and the font; a small file takes it
        let warm = Instant::now();
        open(&mut cx, "\\section{Warm up} 中文 😀 $x$\n", px(900.));
        eprintln!(
            "first window of the run (small file)         {:>9.2?}",
            warm.elapsed()
        );

        // a new window each time: what opening a project costs
        let opens: Vec<Duration> = (0..9)
            .map(|_| {
                let start = Instant::now();
                open(&mut cx, &text, px(900.));
                let elapsed = start.elapsed();
                // the background parse of this one must not run into the next one's timing
                cx.run_until_parked();
                elapsed
            })
            .collect();
        report("open 20k lines in a new window, first frame", opens);

        // in a window that is already open: what clicking a file in the tree costs
        let (window, _) = open(&mut cx, "\\section{Another file}\n", px(900.));
        let opens: Vec<Duration> = (0..20)
            .map(|_| {
                let start = Instant::now();
                cx.update_window(window, |_, window, cx| {
                    window.replace_root(cx, |window, cx| {
                        let document =
                            cx.new(|cx| SharedDocument::new(&text, Some(Language::Latex), cx));
                        EditorView::new(document, window, cx)
                    });
                })
                .unwrap();
                draw(&mut cx, window);
                let elapsed = start.elapsed();
                cx.run_until_parked();
                elapsed
            })
            .collect();
        let open_p99 = report("open 20k lines in an open window, first frame", opens);

        let (window, view) = open(&mut cx, &text, px(900.));
        // let the background parse land, so frames are drawn with colours
        for _ in 0..40 {
            cx.run_until_parked();
            std::thread::sleep(Duration::from_millis(10));
        }
        cx.update_window(window, |_, window, cx| {
            view.update(cx, |view, cx| {
                window.focus(&gpui::Focusable::focus_handle(view, cx), cx);
            });
        })
        .unwrap();
        draw(&mut cx, window);

        let idle: Vec<Duration> = (0..300)
            .map(|_| {
                let start = Instant::now();
                cx.update_window(window, |_, window, _| window.refresh())
                    .unwrap();
                draw(&mut cx, window);
                start.elapsed()
            })
            .collect();
        report("idle frame (nothing changed)", idle);

        // type in the middle of the file as a writer does: words, a command, a new line now and
        // then. Timed: the key's edit with its reparse, and the frame that shows it (the test
        // window draws as part of the event). Work the app does on other threads is let finish
        // between keys, untimed.
        let middle = cx.read(|cx| {
            let buffer = view.read(cx).document().read(cx).buffer();
            let line = (10_000..20_000)
                .find(|line| buffer.line(*line).to_string().starts_with("The quick"))
                .unwrap();
            buffer.line_range(line).end
        });
        cx.update(|cx| {
            view.update(cx, |view, cx| {
                view.set_selections(SelectionSet::cursor(middle), cx);
            });
        });
        draw(&mut cx, window);
        let typed = |c: char| Keystroke {
            modifiers: Modifiers::default(),
            key: c.to_string(),
            key_char: Some(c.to_string()),
        };
        let mut press = |keystroke: Keystroke| {
            let start = Instant::now();
            cx.dispatch_keystroke(window, keystroke);
            let elapsed = start.elapsed();
            cx.run_until_parked();
            elapsed
        };
        let sentence = " and the quick \\emph fox, by (3.2), jumps over it";
        let mut keys = Vec::new();
        for round in 0..16 {
            keys.extend(sentence.chars().map(|c| press(typed(c))));
            if round % 3 == 2 {
                keys.push(press(Keystroke::parse("enter").unwrap()));
            }
        }
        let key_p99 = report("keystroke to frame", keys);
        // a `$` or `{` with no partner turns the 10,000 lines below it into maths or an
        // argument, and its partner turns them back: that reparse takes 50 ms, so it is stopped
        // at its budget and finished in the background. (2d closes them as they are typed.)
        let flips: Vec<Duration> = "${}$"
            .chars()
            .cycle()
            .take(80)
            .map(|c| press(typed(c)))
            .collect();
        let flip_p99 = report("keystroke to frame, an unclosed $ or {", flips);

        // scroll like a trackpad: 600 steps of 37 px, then back by a wheel's three lines
        let mut scroll = |dy: f32, steps: usize| -> Vec<Duration> {
            (0..steps)
                .map(|_| {
                    let start = Instant::now();
                    cx.simulate_event(
                        window,
                        ScrollEvent {
                            position: point(px(400.), px(400.)),
                            delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
                            ..Default::default()
                        },
                    );
                    start.elapsed()
                })
                .collect()
        };
        let mut frames = scroll(-37., 600);
        frames.extend(scroll(63., 300));
        let scroll_p99 = report("scroll frame", frames);

        // a jump across the file, as the outline or SyncTeX makes
        let jumps: Vec<Duration> = (0..100)
            .map(|i| {
                let start = Instant::now();
                cx.update(|cx| view.update(cx, |view, cx| view.go_to_line(i * 197 % 20_000, cx)));
                draw(&mut cx, window);
                start.elapsed()
            })
            .collect();
        report("jump to a far line and draw", jumps);

        assert!(open_p99 < Duration::from_millis(30), "open: {open_p99:?}");
        assert!(key_p99 < Duration::from_millis(4), "keystroke: {key_p99:?}");
        assert!(
            scroll_p99 < Duration::from_millis(4),
            "scroll: {scroll_p99:?}"
        );
        // the budget, then the frame
        let limit = spectrum_editor::FOREGROUND_BUDGET + Duration::from_millis(4);
        assert!(flip_p99 < limit, "unclosed $ or {{: {flip_p99:?}");
    }
}

#[cfg(target_os = "macos")]
fn main() {
    mac::main();
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("frames: skipped (GPUI's visual test context is macOS-only)");
}
