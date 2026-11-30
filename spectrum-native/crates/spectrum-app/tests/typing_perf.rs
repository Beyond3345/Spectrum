//! CPU edit-to-layout at a 120 Hz input cadence, with GPUI's headless text and window backend.
//!
//! ```sh
//! cargo test --offline --release -p spectrum-app --test typing_perf -- --ignored --nocapture
//! ```

use gpui_kit::{AppContext as _, Focusable as _, Keystroke, Modifiers, TestAppContext, px, size};
use spectrum_checkers::SpellChecker;
use spectrum_editor::{
    Document, EditorView, Language, ScopeMap, SelectionSet, SharedDocument, Squiggle, SquiggleKind,
    Syntax, Transaction,
};
use spectrum_theme::{ColourStyle, SpectrumTheme, ThemeMode};
use std::time::{Duration, Instant};

const KEYS: usize = 600;
const WARMUP: usize = 40;
const PHRASE: &str = " and the fox, by equation (3), jumps higher.";
const PERIOD: Duration = Duration::from_nanos(1_000_000_000 / 120);

#[gpui_kit::test]
#[ignore = "isolated release latency measurement"]
fn typing_5000_lines(cx: &mut TestAppContext) {
    if cfg!(debug_assertions) {
        eprintln!("benchmark skipped: run in release");
        return;
    }
    let section = "\\section{Functions}\n\\begin{quote}\nThe quik fox jumps over the lazy dog.\nConsider $f: X \\to Y$ as a map.\n\\end{quote}\n";
    let source = section.repeat(1000);
    assert_eq!(source.lines().count(), 5000);
    let dict = tempfile::tempdir().unwrap();
    let aff = dict.path().join("audit.aff");
    let dic = dict.path().join("audit.dic");
    std::fs::write(&aff, "SET UTF-8\n").unwrap();
    std::fs::write(&dic, "2\nquick\nfox\n").unwrap();
    let checker = SpellChecker::new(&aff, &dic).unwrap();
    assert!(checker.check("quick") && !checker.check("quik"));

    cx.update(|cx| {
        spectrum_theme::init(cx);
        SpectrumTheme::apply(ThemeMode::Light, ColourStyle::Spectrum, cx);
        spectrum_editor::init(cx);
    });
    let window = cx.open_window(size(px(1000.), px(800.)), |window, cx| {
        let document = cx.new(|cx| SharedDocument::new(&source, Some(Language::Latex), cx));
        EditorView::new(document, window, cx)
    });
    cx.run_until_parked();
    let centre = section.len() * 500;
    let typing = centre + section.find("quik").unwrap() + "quik fox".len();
    window
        .update(cx, |editor, window, cx| {
            window.focus(&editor.focus_handle(cx), cx);
            let document = editor.document().read(cx);
            let buffer = document.buffer();
            let syntax = document.syntax().unwrap();
            assert_eq!(syntax.outline(buffer).len(), 1000);
            assert_ne!(syntax.highlight(buffer, 2500..2510).as_slice(), &[]);
            assert!(document.scopes().is_some());
            editor.set_squiggles(
                source
                    .match_indices("quik")
                    .map(|(start, word)| Squiggle {
                        range: start..start + word.len(),
                        kind: SquiggleKind::Spelling,
                    })
                    .collect(),
                cx,
            );
            editor.go_to_line(2502, cx);
            editor.set_selections(SelectionSet::cursor(typing), cx);
        })
        .unwrap();
    cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
        .unwrap();

    let mut total = Vec::with_capacity(KEYS + WARMUP);
    let mut input = Vec::with_capacity(KEYS + WARMUP);
    let mut draw = Vec::with_capacity(KEYS + WARMUP);
    let mut next_key = Instant::now();
    for key in PHRASE.chars().cycle().take(KEYS + WARMUP) {
        std::thread::sleep(next_key.saturating_duration_since(Instant::now()));
        let key = key.to_string();
        let keystroke = Keystroke {
            key: key.clone(),
            key_char: Some(key),
            modifiers: Modifiers::default(),
        };
        let started = Instant::now();
        cx.dispatch_keystroke(window.into(), keystroke);
        let dispatched = Instant::now();
        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
        let drawn = Instant::now();
        input.push(dispatched - started);
        draw.push(drawn - dispatched);
        total.push(drawn - started);
        cx.run_until_parked();
        next_key += PERIOD;
    }
    window
        .update(cx, |editor, _, cx| {
            let document = editor.document().read(cx);
            assert_eq!(document.buffer().len(), source.len() + KEYS + WARMUP);
            assert!(document.scopes().unwrap().depth(2502) > 0);
            assert_eq!(
                document.syntax().unwrap().outline(document.buffer()).len(),
                1000
            );
        })
        .unwrap();
    let p99 = report("5000 lines, 600 keys, 120 Hz, edit to layout", &mut total);
    eprintln!(
        "4 ms p99 target: {}",
        if p99 < 4.0 { "met" } else { "missed" }
    );
    report("keystroke dispatch", &mut input);
    report("headless draw", &mut draw);
    profile_model(&source, typing);
}

fn report(label: &str, samples: &mut [Duration]) -> f64 {
    let samples = &mut samples[WARMUP..];
    samples.sort_unstable();
    let [p50, p95, p99] =
        [50, 95, 99].map(|p| samples[(samples.len() * p).div_ceil(100) - 1].as_secs_f64() * 1000.0);
    eprintln!("{label}: p50={p50:.6} ms p95={p95:.6} ms p99={p99:.6} ms");
    p99
}

// Measure the editor's individual public APIs on the same input. Any fallback parse happens
// between samples, like the UI's background parse, so it does not enter the foreground timing.
fn profile_model(source: &str, cursor: usize) {
    let mut doc = Document::from_text(source);
    let mut syntax = Syntax::new(Language::Latex, doc.buffer());
    syntax.parse(doc.buffer());
    let mut scopes = ScopeMap::new(Language::Latex, doc.buffer());
    let mut selection = SelectionSet::cursor(cursor);
    let mut edits = Vec::with_capacity(KEYS + WARMUP);
    let mut rescans = Vec::with_capacity(KEYS + WARMUP);
    let mut fallbacks = 0;
    for key in PHRASE.chars().cycle().take(KEYS + WARMUP) {
        let edit = Transaction::insert(&selection, &key.to_string());
        let applied = doc.apply(edit, &selection, Instant::now());
        selection = applied.selections;

        let started = Instant::now();
        syntax.edit(doc.buffer(), &applied.changes);
        edits.push(started.elapsed());

        let started = Instant::now();
        scopes.update(doc.buffer(), &applied.changes);
        rescans.push(started.elapsed());
        if syntax.tree().is_none() {
            fallbacks += 1;
            syntax.parse(doc.buffer());
        }
    }
    report("Syntax::edit", &mut edits);
    report("ScopeMap::update", &mut rescans);
    eprintln!(
        "foreground syntax budget exhausted on {fallbacks} of {} keys",
        KEYS + WARMUP
    );
}
