use serde_json::Value;

use super::*;

fn fixture(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_default()
}

#[test]
fn reads_nasa_ads() {
    let r = parse_ads(&fixture(include_str!(
        "../../../../tests/fixtures/research/ads.json"
    )));
    assert_eq!(r.len(), 2);
    assert_eq!(r[0].title, "The Structure of Cold Dark Matter Halos");
    assert_eq!(r[0].authors[0], "Julio F. Navarro");
    assert_eq!(
        (r[0].year.as_str(), r[0].doi.as_str()),
        ("1996", "10.1086/177173")
    );
    assert_eq!(r[0].arxiv, "astro-ph/9508025");
    assert_eq!(r[0].open_access, "https://arxiv.org/pdf/astro-ph/9508025");
    assert_eq!(r[0].citations, Some(9101));
    assert_eq!(r[0].preprint, Some(false));
    assert_eq!(
        r[0].url,
        "https://ui.adsabs.harvard.edu/abs/1996ApJ...462..563N"
    );
    assert_eq!(r[1].title, "Halo shapes & baryons");
    assert_eq!(r[1].preprint, Some(true));
    assert_eq!(r[1].sources, ["ads"]);
}

#[test]
fn reads_core() {
    let r = parse_core(&fixture(include_str!(
        "../../../../tests/fixtures/research/core.json"
    )));
    assert_eq!(r.len(), 2);
    assert_eq!(r[0].doi, "10.1000/XYZ.123");
    assert_eq!(r[0].venue, "Journal of Open Research");
    assert_eq!(r[0].authors, ["Jane Smith", "Wen Lee"]);
    assert_eq!(r[0].open_access, "https://core.ac.uk/download/82734361.pdf");
    assert_eq!(r[0].url, "https://core.ac.uk/works/82734361");
    assert_eq!(r[1].venue, "University of Somewhere");
    assert!(r[1].open_access.is_empty() && r[1].arxiv.is_empty());
}

#[test]
fn reads_ieee_xplore() {
    let r = parse_ieee(&fixture(include_str!(
        "../../../../tests/fixtures/research/ieee.json"
    )));
    assert_eq!(r[0].title, "Low-Power Subthreshold CMOS Biasing");
    assert_eq!(r[0].authors, ["L. Chen", "R. Patel"]);
    assert_eq!(r[0].year, "2024");
    assert_eq!(r[0].venue, "IEEE Journal of Solid-State Circuits");
    assert!(r[0].open_access.contains("arnumber=10500000"));
    assert_eq!(r[1].year, "2023");
    assert!(
        r[1].open_access.is_empty(),
        "a locked paper has no open copy"
    );
    assert_eq!(r[1].url, "https://ieeexplore.ieee.org/document/1/");
}

#[test]
fn reads_springer_nature() {
    let r = parse_springer(&fixture(include_str!(
        "../../../../tests/fixtures/research/springer.json"
    )));
    assert_eq!(r[0].authors, ["Maria Garcia", "Chidi Okafor"]);
    assert_eq!(r[0].year, "2020");
    assert!(r[0].open_access.starts_with("http://dx.doi.org/"));
    assert_eq!(r[1].abstract_text, "Chapter abstract.");
    assert!(r[1].open_access.is_empty());
}

#[test]
fn reads_scopus() {
    let r = parse_scopus(&fixture(include_str!(
        "../../../../tests/fixtures/research/scopus.json"
    )));
    assert_eq!(r.len(), 2);
    assert_eq!(r[0].title, "Gut microbiota and obesity");
    assert_eq!(r[0].authors, ["Turnbaugh P.J."]);
    assert_eq!((r[0].year.as_str(), r[0].citations), ("2006", Some(9000)));
    assert!(r[0].url.starts_with("https://www.scopus.com/"));
    assert!(r[0].open_access.is_empty());
    assert_eq!(
        r[1].open_access,
        "https://doi.org/10.1371/journal.pone.0000001"
    );
    let empty = fixture(
        r#"{"search-results":{"opensearch:totalResults":"0","entry":[{"@_fa":"true","error":"Result set was empty"}]}}"#,
    );
    assert!(parse_scopus(&empty).is_empty());
}
