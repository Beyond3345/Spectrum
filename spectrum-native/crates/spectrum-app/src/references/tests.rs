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
    assert_eq!(label_of("author"), "Authors (separated by “and”)");
    assert_eq!(standard_name(CitationStandard::Apa7), "APA 7 (Default)");
    assert_eq!(standard_name(CitationStandard::Ieee), "IEEE");
}
