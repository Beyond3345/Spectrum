#![allow(clippy::unwrap_used, reason = "test helpers")]

use spectrum_references::research::ResearchResult;

use spectrum_i18n::Locale;

use super::view::meta_line;
use super::{ResearchPanel, Show};
use gpui_kit::base::Root;
use gpui_kit::{AppContext as _, Entity, TestAppContext, VisualTestContext, px, size};
use spectrum_theme::{ColourStyle, ThemeMode};

#[test]
fn meta_lines_and_filters() {
    let r = ResearchResult {
        authors: vec!["R. C. Jaeger".into(), "T. N. Blalock".into()],
        year: "2023".into(),
        doi: "10.1/x".into(),
        ..ResearchResult::default()
    };
    assert_eq!(
        meta_line(&r, Locale::EnAu),
        "R. C. Jaeger, T. N. Blalock • 2023 • DOI verified"
    );
    let many = ResearchResult {
        authors: vec!["A".into(), "B".into(), "C".into()],
        venue: "Nature".into(),
        ..ResearchResult::default()
    };
    assert_eq!(meta_line(&many, Locale::EnAu), "A et al. • Nature");
    assert!(Show::Kept.shows("keep") && !Show::Kept.shows(""));
    assert!(Show::Undecided.shows("") && !Show::Undecided.shows("drop"));
    assert!(Show::All.shows("drop"));
}

/// The panel alone in a narrow window, over a project folder and without the keychain.
fn panel<'a>(
    root: &std::path::Path,
    cx: &'a mut TestAppContext,
) -> (&'a mut VisualTestContext, Entity<ResearchPanel>) {
    cx.executor().allow_parking();
    let _ = crate::runtime::init();
    cx.update(|cx| crate::init(ThemeMode::Light, ColourStyle::Spectrum, cx));
    let mut made = None;
    let root = root.to_path_buf();
    let window = cx.add_window(|window, cx| {
        let none = std::rc::Rc::new(|_: &gpui_kit::App| None);
        let panel = cx.new(|cx| ResearchPanel::new(root, None, none, window, cx));
        made = Some(panel.clone());
        Root::new(panel, window, cx)
    });
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(size(px(268.), px(800.)));
    cx.run_until_parked();
    (cx, made.unwrap())
}

/// visual-06
#[gpui_kit::test]
fn the_question_comes_before_the_sources(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (cx, _panel) = panel(dir.path(), cx);
    let question = cx.debug_bounds("research-question").unwrap();
    let sources = cx.debug_bounds("research-sources").unwrap();
    assert!(question.bottom() <= sources.top(), "the question is first");
    assert!(
        sources.size.height <= px(90.),
        "the sources take {:?}",
        sources.size.height
    );
}

fn session(root: &std::path::Path, id: &str) {
    let result = |id: &str| ResearchResult {
        id: id.into(),
        title: id.into(),
        ..ResearchResult::default()
    };
    let session = serde_json::json!({
        "id": id, "question": id, "sources": [], "runs": [],
        "results": [result("one"), result("two")],
        "createdAt": "2026-12-01T00:00:00Z", "updatedAt": "2026-12-01T00:00:00Z",
    });
    let folder = root.join(".spectrum").join("research");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(format!("{id}.json")), session.to_string()).unwrap();
}

fn wait(
    cx: &mut VisualTestContext,
    panel: &Entity<ResearchPanel>,
    done: impl Fn(&ResearchPanel) -> bool,
) {
    for _ in 0..500 {
        cx.run_until_parked();
        if cx.read(|cx| done(panel.read(cx))) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("timed out");
}

const FIRST: &str = "11111111-1111-4111-8111-111111111111";
const SECOND: &str = "22222222-2222-4222-8222-222222222222";

/// panels-13
#[gpui_kit::test]
fn a_save_that_ends_late_never_brings_its_session_back(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    session(dir.path(), FIRST);
    session(dir.path(), SECOND);
    let (cx, panel) = panel(dir.path(), cx);
    let open = |cx: &mut VisualTestContext, id: Option<&str>| {
        let id = id.map(str::to_owned);
        cx.update(|_, cx| panel.update(cx, |p, cx| p.open_session(id, cx)));
    };
    let shown = |p: &ResearchPanel| p.session.as_ref().map(|s| s.id.clone());
    open(cx, Some(FIRST));
    wait(cx, &panel, |p| p.session.is_some());
    let saves = |cx: &mut VisualTestContext| cx.read(|cx| panel.read(cx).saving);

    // left for all sessions while a reason is saved
    cx.update(|_, cx| panel.update(cx, |p, cx| p.decide("one", "keep", cx)));
    open(cx, None);
    wait(cx, &panel, |p| p.saving == 0);
    assert_eq!(cx.read(|cx| shown(panel.read(cx))), None);

    // left while it was still being read
    open(cx, Some(FIRST));
    open(cx, None);
    for _ in 0..20 {
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(cx.read(|cx| shown(panel.read(cx))), None);

    // two choices one after the other: neither goes away while the other is saved
    open(cx, Some(SECOND));
    wait(cx, &panel, |p| p.session.is_some());
    cx.update(|_, cx| {
        panel.update(cx, |p, cx| {
            p.decide("one", "keep", cx);
            p.decide("two", "keep", cx);
        });
    });
    for _ in 0..500 {
        cx.run_until_parked();
        cx.read(|cx| {
            let results = &panel.read(cx).session.as_ref().unwrap().results;
            assert!(
                results.iter().all(|r| r.decision == "keep"),
                "a choice was undone"
            );
        });
        if saves(cx) == 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(saves(cx), 0);
}

/// panels-32
#[gpui_kit::test]
fn results_are_walked_and_kept_by_key(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    session(dir.path(), FIRST);
    let (cx, panel) = panel(dir.path(), cx);
    wait(cx, &panel, |p| !p.sessions.is_empty());
    cx.update(|window, cx| {
        let focus = gpui_kit::Focusable::focus_handle(panel.read(cx), cx);
        focus.focus(window, cx);
    });
    cx.run_until_parked();
    // Enter on the saved session opens it
    cx.simulate_keystrokes("down");
    crate::rows::press_enter(cx);
    wait(cx, &panel, |p| p.session.is_some());
    let decisions = |cx: &mut VisualTestContext| {
        cx.read(|cx| {
            let session = panel.read(cx).session.as_ref().unwrap();
            let all = session.results.iter().map(|r| r.decision.clone());
            all.collect::<Vec<_>>()
        })
    };
    cx.simulate_keystrokes("home k down d");
    wait(cx, &panel, |p| p.saving == 0);
    assert_eq!(decisions(cx), ["keep", "drop"]);
}
