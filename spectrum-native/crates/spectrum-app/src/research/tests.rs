use spectrum_references::research::ResearchResult;

use spectrum_i18n::Locale;

use super::Show;
use super::view::meta_line;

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
