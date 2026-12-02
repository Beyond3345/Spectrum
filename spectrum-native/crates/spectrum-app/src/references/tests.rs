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
