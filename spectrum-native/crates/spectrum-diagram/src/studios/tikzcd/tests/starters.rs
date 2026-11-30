//! The starters' own 2.8 files (`assets/diagram/starters.json`, written by 2.8 itself): each
//! drawing's model and its code, compared with this build's.

use super::super::code::code;
use super::super::examples::STARTERS;
use super::super::model::Model;
use base64::Engine as _;
use serde_json::Value;

const FILES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/diagram/starters.json"
));

#[test]
fn every_starter_is_2_8s_own_drawing() {
    let files: Value = serde_json::from_str(FILES).unwrap();
    for starter in STARTERS {
        let text = files[starter.id].as_str().unwrap();
        let mark = text.lines().next_back().unwrap();
        let encoded = mark.split_whitespace().nth(3).unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .unwrap();
        let drawing: Value = serde_json::from_slice(&bytes).unwrap();
        let expected = Model::read(&drawing["model"]).unwrap();
        assert_eq!((starter.model)(), expected, "{}", starter.id);
        let begin = text.find("\\begin{tikzcd}").unwrap();
        let end = text.find("\\end{tikzcd}\n").unwrap() + "\\end{tikzcd}\n".len();
        assert_eq!(code(&expected).body, &text[begin..end], "{}", starter.id);
    }
}
