use spectrum_i18n::Locale;
use spectrum_references::CitationStandard;

use super::card::{card_order, label_of};
use super::view::standard_name;

#[test]
fn card_fields_and_names() {
    let order = card_order("article", &[]);
    assert_eq!(&order[..3], ["year", "title", "author"]);
    assert!(order.contains(&"journal".to_owned()));
    let online = card_order("online", &[("date".into(), "2024-01-02".into())]);
    assert_eq!(online[0], "date");
    let en = Locale::EnAu;
    assert_eq!(label_of("author", en), "Authors (separated by “and”)");
    assert_eq!(label_of("doi", en), "DOI");
    assert_eq!(label_of("pages", Locale::ZhTw), "頁碼");
    assert_eq!(standard_name(CitationStandard::Apa7, en), "APA 7 (Default)");
    assert_eq!(standard_name(CitationStandard::Ieee, en), "IEEE");
}

/// R8: an edition picked from the card's menu puts its year, publisher, ISBN and edition in the boxes;
/// a key typed by hand stays.
#[gpui_kit::test]
fn an_edition_fills_the_cards_boxes(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{AppContext as _, VisualTestContext};
    use spectrum_references::{Draft, Edition, ItemResult, Resolved, Status};
    use spectrum_theme::{ColourStyle, SpectrumTheme, ThemeMode};

    cx.update(|cx| {
        cx.set_global(SpectrumTheme::new(
            ThemeMode::Light,
            ColourStyle::Spectrum,
            gpui_kit::WindowAppearance::Light,
        ));
        crate::init(ThemeMode::Light, ColourStyle::Spectrum, cx);
    });
    let mut made = None;
    let window = cx.add_window(|window, cx| {
        let h = cx.new(|cx| super::ReferenceHelper::new("/p".into(), None, window, cx));
        made = Some(h.clone());
        gpui_kit::base::Root::new(h, window, cx)
    });
    let helper = made.unwrap_or_else(|| panic!("no helper"));
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    let mut draft = Draft {
        kind: "book".into(),
        key: "mine".into(),
        ..Draft::default()
    };
    draft.set("title", "Deep Learning");
    draft.set("author", "Goodfellow, Ian");
    draft.set("year", "2016");
    let result = ItemResult {
        input: "x".into(),
        status: Status::Draft,
        key: String::new(),
        bibtex: String::new(),
        bib_file: String::new(),
        title: String::new(),
        authors: Vec::new(),
        year: String::new(),
        doi: String::new(),
        message: String::new(),
        candidates: Vec::new(),
        draft: Some(draft),
        source: "Open Library".into(),
        verified: true,
        work: String::new(),
    };
    let ed = Edition {
        isbn: "9780262035613".into(),
        year: "2017".into(),
        publisher: "MIT Press".into(),
        edition: "2".into(),
        ..Edition::default()
    };
    helper.update_in(cx, |h, window, cx| {
        h.show_resolved(
            Resolved {
                results: vec![result],
                bib_file: String::new(),
                bib_included: false,
                style: spectrum_references::Style::default(),
                keys: Vec::new(),
            },
            window,
            cx,
        );
        let mut card = h.cards.remove(0);
        card.use_edition(&ed, window, cx);
        let d = card.draft(cx);
        assert_eq!(d.get("year"), "2017");
        assert_eq!(d.get("publisher"), "MIT Press");
        assert_eq!(d.get("isbn"), "9780262035613");
        assert_eq!(d.get("edition"), "2");
        assert_eq!(d.key, "mine");
    });
}

/// panels-14: a lookup's end leaves the other questions, the cards and what was typed meanwhile.
#[gpui_kit::test]
fn a_lookup_drops_nothing_still_open(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{AppContext as _, VisualTestContext};
    use spectrum_references::{Draft, ItemResult, Resolved, Status};
    use spectrum_theme::{ColourStyle, ThemeMode};

    cx.update(|cx| crate::init(ThemeMode::Light, ColourStyle::Spectrum, cx));
    let mut made = None;
    let window = cx.add_window(|window, cx| {
        let h = cx.new(|cx| super::ReferenceHelper::new("/p".into(), None, window, cx));
        made = Some(h.clone());
        gpui_kit::base::Root::new(h, window, cx)
    });
    let helper = made.unwrap_or_else(|| panic!("no helper"));
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    let item = |input: &str, status: Status| ItemResult {
        input: input.into(),
        status,
        key: String::new(),
        bibtex: String::new(),
        bib_file: String::new(),
        title: String::new(),
        authors: Vec::new(),
        year: String::new(),
        doi: String::new(),
        message: String::new(),
        candidates: Vec::new(),
        draft: Some(Draft::default()),
        source: String::new(),
        verified: true,
        work: String::new(),
    };
    let found = |results: Vec<ItemResult>| Resolved {
        results,
        bib_file: String::new(),
        bib_included: false,
        style: spectrum_references::Style::default(),
        keys: Vec::new(),
    };
    helper.update_in(cx, |h, window, cx| {
        let asked = vec![item("one", Status::Choose), item("two", Status::Choose)];
        h.show_resolved(found(asked), window, cx);
        h.chosen(
            "one",
            Ok(found(vec![item("10.1/a", Status::Draft)])),
            window,
            cx,
        );
        let left: Vec<&str> = h.others.iter().map(|r| r.input.as_str()).collect();
        assert_eq!(left, ["two"], "the other question went too");
        assert_eq!(h.cards.len(), 1);
        h.input
            .update(cx, |i, cx| i.set_value("the next one", window, cx));
        h.resolved(
            "10.1/b",
            Ok(found(vec![item("10.1/b", Status::Draft)])),
            window,
            cx,
        );
        assert_eq!(h.input.read(cx).value(), "the next one", "typed meanwhile");
        assert_eq!((h.cards.len(), h.others.len()), (2, 1));
    });
}

/// panels-31: Add takes its own card away, wherever it is by the time the entry is written.
#[gpui_kit::test]
fn an_added_card_goes_though_the_others_moved(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{AppContext as _, VisualTestContext};
    use spectrum_theme::{ColourStyle, ThemeMode};

    cx.executor().allow_parking();
    let _ = crate::runtime::init();
    cx.update(|cx| crate::init(ThemeMode::Light, ColourStyle::Spectrum, cx));
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let root = dir.path().to_path_buf();
    let mut made = None;
    let window = cx.add_window(|window, cx| {
        let h = cx.new(|cx| super::ReferenceHelper::new(root, None, window, cx));
        made = Some(h.clone());
        gpui_kit::base::Root::new(h, window, cx)
    });
    let helper = made.unwrap_or_else(|| panic!("no helper"));
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    helper.update_in(cx, |h, window, cx| {
        h.new_of_kind("book", window, cx);
        h.new_of_kind("misc", window, cx);
    });
    let settle = |cx: &mut VisualTestContext, done: &dyn Fn(&super::ReferenceHelper) -> bool| {
        for _ in 0..400 {
            cx.run_until_parked();
            if cx.read(|cx| done(helper.read(cx))) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("timed out");
    };
    settle(cx, &|h| h.cards.len() == 2);
    let last = helper.update_in(cx, |h, window, cx| {
        let card = &h.cards[1];
        card.key.update(cx, |i, cx| i.set_value("mine", window, cx));
        for (name, field) in &card.fields {
            if name == "title" {
                field.update(cx, |i, cx| i.set_value("A title", window, cx));
            }
        }
        let id = card.key.entity_id();
        h.add(1, false, cx);
        // the one before it is dismissed meanwhile
        h.cards.remove(0);
        id
    });
    settle(cx, &|h| !h.busy);
    let (left, status) = cx.read(|cx| {
        let h = helper.read(cx);
        (
            h.cards.iter().any(|c| c.key.entity_id() == last),
            h.status.clone(),
        )
    });
    assert!(!left, "the added card is still there: {status}");
}
