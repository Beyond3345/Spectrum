//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms)] // different strings that read the same
pub(super) fn text(key: Key) -> &'static str {
    match key {
        Key::Research => "Research",
        Key::References => "References",
        Key::Todos => "To-dos",
        Key::Checkpoints => "Checkpoints",
        Key::Versions => "Versions",
    }
}
